use std::time::Duration;

use muxbg_proto::geometry::Size;
use muxbg_proto::holder::ServerToHolder;
use tokio::sync::mpsc::Sender;

#[derive(Clone, Debug)]
pub struct HolderLink {
    sender: Sender<ServerToHolder>,
    pid: Option<u32>,
}

impl HolderLink {
    pub fn new(sender: Sender<ServerToHolder>) -> Self {
        Self { sender, pid: None }
    }

    pub fn with_pid(mut self, pid: Option<u32>) -> Self {
        self.pid = pid;
        self
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    async fn send(&self, message: ServerToHolder) -> bool {
        match tokio::time::timeout(Duration::from_secs(2), self.sender.send(message)).await {
            Ok(Ok(())) => true,
            Ok(Err(_)) => false,
            Err(_) => {
                tracing::warn!("holder queue is full, dropping message");
                false
            }
        }
    }

    pub async fn input(&self, data: Vec<u8>) -> bool {
        self.send(ServerToHolder::Input { data }).await
    }

    pub async fn resize(&self, size: Size) -> bool {
        self.send(ServerToHolder::Resize { size }).await
    }

    pub async fn subscribe(&self, from: u64) -> bool {
        self.send(ServerToHolder::Subscribe { from: Some(from) })
            .await
    }

    pub async fn nudge(&self) -> bool {
        self.send(ServerToHolder::Nudge).await
    }

    pub async fn shutdown(&self) -> bool {
        self.send(ServerToHolder::Shutdown).await
    }
}

#[cfg(unix)]
pub mod unix {
    use std::path::Path;
    use std::process::Stdio;
    use std::time::Duration;

    use muxbg_proto::geometry::Size;
    use muxbg_proto::holder::{HolderToServer, ServerToHolder};
    use muxbg_proto::ids::PaneId;
    use muxbg_proto::version::{check, PROTOCOL_VERSION};
    use muxbg_proto::wire::tokio_wire::{read_frame, write_frame};
    use muxbg_pty::CommandSpec;
    use tokio::net::UnixStream;
    use tokio::sync::mpsc;

    use crate::events::CoreEvent;
    use crate::holder::HolderLink;

    pub const HOLDER_QUEUE: usize = 256;

    pub async fn connect(
        socket: &Path,
        pane: PaneId,
        core: mpsc::Sender<CoreEvent>,
    ) -> anyhow::Result<HolderLink> {
        let stream = UnixStream::connect(socket).await?;
        let pid = stream
            .peer_cred()
            .ok()
            .and_then(|credentials| credentials.pid())
            .and_then(|pid| u32::try_from(pid).ok());
        let (mut reader, mut writer) = stream.into_split();
        let (sender, mut receiver) = mpsc::channel::<ServerToHolder>(HOLDER_QUEUE);
        tokio::spawn(async move {
            if write_frame(
                &mut writer,
                &ServerToHolder::Hello {
                    version: PROTOCOL_VERSION,
                },
            )
            .await
            .is_err()
            {
                return;
            }
            while let Some(message) = receiver.recv().await {
                if write_frame(&mut writer, &message).await.is_err() {
                    break;
                }
            }
        });
        tokio::spawn(async move {
            loop {
                match read_frame::<_, HolderToServer>(&mut reader).await {
                    Ok(HolderToServer::Hello { version }) => {
                        if check(version).is_err() {
                            tracing::error!(pane = %pane, version, "holder protocol mismatch");
                            break;
                        }
                    }
                    Ok(HolderToServer::Output { seq, data }) => {
                        if core
                            .send(CoreEvent::HolderOutput { pane, seq, data })
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    Ok(HolderToServer::Replay { next_seq }) => {
                        if core
                            .send(CoreEvent::HolderReplayDone { pane, next_seq })
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    Ok(HolderToServer::Exited { code }) => {
                        let _ = core.send(CoreEvent::HolderExited { pane, code }).await;
                        break;
                    }
                    Err(_) => break,
                }
            }
            let _ = core.send(CoreEvent::HolderGone { pane }).await;
        });
        Ok(HolderLink::new(sender).with_pid(pid))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn spawn(
        binary: &Path,
        socket: &Path,
        spec: &CommandSpec,
        size: Size,
        ring_bytes: usize,
        log: &Path,
        pane: PaneId,
        core: mpsc::Sender<CoreEvent>,
    ) -> anyhow::Result<HolderLink> {
        if let Some(parent) = socket.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if socket.exists() {
            let _ = std::fs::remove_file(socket);
        }
        let mut command = tokio::process::Command::new(binary);
        command
            .arg("--socket")
            .arg(socket)
            .arg("--cols")
            .arg(size.cols.to_string())
            .arg("--rows")
            .arg(size.rows.to_string())
            .arg("--ring-bytes")
            .arg(ring_bytes.to_string())
            .arg("--log")
            .arg(log)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(cwd) = &spec.cwd {
            command.arg("--cwd").arg(cwd);
        }
        for (key, value) in &spec.env {
            command.env(key, value);
        }
        command.arg("--").arg(&spec.program).args(&spec.args);
        let mut child = command.spawn()?;
        let mut connected = None;
        for _ in 0..100 {
            match connect(socket, pane, core.clone()).await {
                Ok(link) => {
                    connected = Some(link);
                    break;
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
        match connected {
            Some(link) => {
                tokio::spawn(async move {
                    let _ = child.wait().await;
                });
                Ok(link)
            }
            None => {
                let _ = child.start_kill();
                let _ = child.wait().await;
                anyhow::bail!("holder did not start listening on {}", socket.display())
            }
        }
    }
}
