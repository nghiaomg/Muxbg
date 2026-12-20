#![cfg(unix)]

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use muxbg_proto::holder::{HolderToServer, ServerToHolder};
use muxbg_proto::version::PROTOCOL_VERSION;
use muxbg_proto::wire::{read_frame, write_frame};

fn connect(socket: &Path) -> UnixStream {
    for _ in 0..200 {
        if let Ok(stream) = UnixStream::connect(socket) {
            return stream;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("holder did not listen on {}", socket.display());
}

fn handshake(stream: &mut UnixStream) {
    write_frame(
        stream,
        &ServerToHolder::Hello {
            version: PROTOCOL_VERSION,
        },
    )
    .unwrap();
    let hello: HolderToServer = read_frame(stream).unwrap();
    match hello {
        HolderToServer::Hello { version } => assert_eq!(version, PROTOCOL_VERSION),
        other => panic!("unexpected hello: {other:?}"),
    }
}

fn read_output(stream: &mut UnixStream, needle: &str) -> String {
    let mut output = String::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match read_frame::<_, HolderToServer>(stream) {
            Ok(HolderToServer::Output { data, .. }) => {
                output.push_str(&String::from_utf8_lossy(&data));
                if output.contains(needle) {
                    return output;
                }
            }
            Ok(HolderToServer::Replay { .. }) => {}
            Ok(HolderToServer::Exited { .. }) => {}
            Ok(_) => {}
            Err(error) => panic!("holder stream failed: {error}"),
        }
    }
    panic!("never saw {needle:?}, output was {output:?}");
}

#[test]
fn output_survives_server_disconnect_and_replays() {
    struct LogPrinter(std::path::PathBuf);
    impl Drop for LogPrinter {
        fn drop(&mut self) {
            if std::thread::panicking() {
                eprintln!(
                    "holder log:\n{}",
                    std::fs::read_to_string(&self.0).unwrap_or_default()
                );
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("pane.sock");
    let log = dir.path().join("holder.log");
    let _log_printer = LogPrinter(log.clone());
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_muxbg-holder"))
        .arg("--socket")
        .arg(&socket)
        .arg("--cols")
        .arg("80")
        .arg("--rows")
        .arg("24")
        .arg("--log")
        .arg(&log)
        .arg("--")
        .arg("sh")
        .arg("-c")
        .arg("printf 'hello from holder'; sleep 30")
        .spawn()
        .unwrap();

    let mut first = connect(&socket);
    handshake(&mut first);
    write_frame(&mut first, &ServerToHolder::Subscribe { from: None }).unwrap();
    let output = read_output(&mut first, "hello from holder");
    assert!(output.contains("hello from holder"));

    drop(first);
    std::thread::sleep(Duration::from_millis(100));

    let mut second = connect(&socket);
    handshake(&mut second);
    write_frame(&mut second, &ServerToHolder::Subscribe { from: Some(0) }).unwrap();
    let replayed = read_output(&mut second, "hello from holder");
    assert!(replayed.contains("hello from holder"));

    assert!(
        child.try_wait().unwrap().is_none(),
        "holder exited early; log:\n{}",
        std::fs::read_to_string(&log).unwrap_or_default()
    );
    let shutdown = write_frame(&mut second, &ServerToHolder::Shutdown);
    if shutdown.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    assert!(
        shutdown.is_ok(),
        "holder closed the connection; log:\n{}",
        std::fs::read_to_string(&log).unwrap_or_default()
    );
}
