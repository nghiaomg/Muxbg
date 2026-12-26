# Muxbg

**Website:** https://nghiaomg.github.io/Muxbg/

A resilient terminal multiplexer written in Rust. Sessions survive server crashes, client disconnects and SSH drops because the PTYs are owned by small per-pane holder processes, not by the orchestrating server.

## Why

A classic multiplexer keeps every PTY, every child process and all session state inside one server process. If that process crashes, is OOM-killed or receives the wrong signal, every shell dies with it.

Muxbg separates the two responsibilities:

- **Holder** (`muxbg-holder`): one tiny process per pane. It owns the PTY master, the child process and a bounded ring buffer of recent output. It has no UI, no layout and no VT parsing.
- **Server** (`muxbg-server`): layout, terminal emulation, input routing, rendering, persistence. It can die and restart without touching the shells.
- **Client** (`muxbg` attach): reads the terminal, parses the prefix key, sends semantic key events and draws frames. It reconnects automatically.

```
┌──────────┐  unix socket   ┌────────────────┐  unix socket   ┌─────────────────┐
│  muxbg   │ ─────────────> │  muxbg-server  │ ─────────────> │  muxbg-holder   │──PTY──> shell
│ (client) │                │ layout, state, │                │  (1 per pane)   │
└──────────┘                │ render, input  │                │ PTY + ring buf  │
                            └───────┬────────┘                └─────────────────┘
                                    │ persisted state
                                    ▼
                         ~/.local/state/muxbg/state.toml
```

When the server restarts it loads `state.toml`, reconnects to every holder socket, replays the ring buffer into fresh terminal emulators, then sends `SIGWINCH` so full-screen applications redraw themselves.

## What survives what

| Failure | Shell / PTY | Server | Other panes | Client |
| --- | --- | --- | --- | --- |
| Client killed or SSH dropped | survives | survives | unaffected | reattach later |
| Server `SIGKILL` / crash | survives in holders | restarts (systemd or next attach) | unaffected | reconnects automatically |
| Holder crash | that pane is lost | drops the pane | unaffected | keeps working |
| Shell exits | pane closes | session ends if it was the last pane | unaffected | exits |
| Client detaches | survives | survives | unaffected | exits cleanly |

## Features (v1)

- Sessions, windows and panes with horizontal / vertical splits
- Directional focus, pane resize, zoom, close
- Attach, detach, reattach, multiple sessions, session listing and killing
- Scrollback (10,000 lines by default), mouse-wheel scrolling and a visual copy mode
- Mouse forwarding into programs that ask for it, and synchronized screen updates
- TOML configuration with hot reload, configurable prefix and keybindings
- Status bar with configurable templates
- Bounded buffering at every hop: holder ring buffer, IPC queues, scrollback
- Persistent state with debounced atomic writes and startup reconciliation

## Not in v1

Windows runtime, full tmux command compatibility, a plugin system, Sixel / Kitty graphics, server-side multi-client sizing (the most recently attached client's size wins).

## Layout

```
crates/
  muxbg-proto/    wire messages, ids, geometry, cells, colors, keys, framing
  muxbg-pty/      PTY spawn / resize / IO (portable-pty)
  muxbg-holder/   per-pane PTY holder: ring buffer + subscriber fan-out
  muxbg-term/     VT emulator: grid, scrollback, SGR, charsets, modes
  muxbg-layout/   split tree, geometry, focus, resize
  muxbg-state/    persisted snapshots, paths, debounced saver, reconcile
  muxbg-server/   session/window/pane orchestration, attach, rendering
  muxbg-client/   input mapping, diff renderer, copy mode, reconnect
  muxbg/          `muxbg` CLI
xtask/            layer-boundary checker
scripts/          chaos test
fuzz/             cargo-fuzz target for the VT parser
```

### Layer rules

`muxbg-server` is layer A, `muxbg-client` is layer B. They must never import each other. Shared foundations (`proto`, `config`, `layout`, `term`, `state`, `pty`) form layer C and must not import A or B. The CLI sits above all layers and may use both.

`cargo run -p xtask` parses every crate manifest and fails on a violation.

## Install

### Linux and macOS (release binary)

One command, always the latest GitHub release:

```sh
curl -fsSL https://raw.githubusercontent.com/nghiaomg/Muxbg/main/scripts/install-release.sh | sh
```

The installer detects the OS and architecture, downloads the matching release asset with `curl` or `wget`, verifies the SHA-256 checksum when possible, and installs into `/usr/local/bin` for root or `~/.local/bin` otherwise. When there is no prebuilt binary for the platform it falls back to `cargo install` from source. Override the destination with `MUXBG_BIN_DIR`.

The Linux x86_64 tarball can also be downloaded directly:

```sh
mkdir -p ~/.local/bin && curl -fsSL https://github.com/nghiaomg/Muxbg/releases/latest/download/muxbg-x86_64-unknown-linux-gnu.tar.gz | tar -xz -C ~/.local/bin
```

Make sure the install directory is on your `PATH`. The tarball contains `muxbg`, `muxbg-server` and `muxbg-holder`; a `.sha256` checksum is published next to it.

### Linux and macOS from source

```sh
bash scripts/install.sh
```

Installs `muxbg`, `muxbg-server` and `muxbg-holder` into `~/.local/bin` by default. Use `--prefix /usr/local` or `--bin-dir DIR` to change the location, and `--debug` for a debug build.

### Windows

Windows is not a supported runtime yet (see the limitations above); the project builds and its unit tests run there. To build and install the executables anyway:

```powershell
.\scripts\install.ps1
```

Installs into `%USERPROFILE%\.cargo\bin` by default. Use `-Destination DIR` or `-DebugBuild` to change that.

### From source with cargo

```sh
cargo build --release
cargo install --path crates/muxbg
cargo install --path crates/muxbg-server
cargo install --path crates/muxbg-holder
```

The three binaries are `muxbg`, `muxbg-server` and `muxbg-holder`. The CLI looks for the server and holder next to its own executable first, then on `PATH`.

## Usage

```sh
muxbg                        # attach, or show a guide when no session exists
muxbg attach -t work         # attach to a named session
muxbg new -s work            # create a session and exit
muxbg new work               # same, with the name as a positional argument
muxbg new -s work -c ~/code  # create a session with a working directory
muxbg ls                     # list sessions
muxbg k 3                    # kill session id 3
muxbg kill-session -t work   # kill session by name
muxbg server                 # start the server (daemonized)
muxbg server --foreground    # run in the foreground (for systemd)
```

Global options for attach-like commands: `-t/--target`, `-c/--config`, `--socket`.

Short aliases: `a` / `at` for attach, `n` for new, `l` for ls, `k` for kill-session, `s` for server. Longer aliases such as `new-session`, `list-sessions`, `kill` and `srv` are accepted too.

`muxbg ls` prints a table:

```
ID  NAME  WINDOWS  PANES  ATTACHED
--  ----  -------  -----  --------
0   main  1        1      0
1   work  2        3      1
```

Session IDs start at 0, increase monotonically and are never reused, so an ID stays valid across server restarts (it is stored in `state.toml`). Kill by ID with `muxbg k <ID>` or by name with `muxbg kill-session -t <NAME>`.

## Default keybindings

Prefix is `Ctrl-b`.

| Key | Action |
| --- | --- |
| `prefix` `c` | new window |
| `prefix` `%` | split vertically (side by side) |
| `prefix` `"` | split horizontally (stacked) |
| `prefix` `x` | close pane |
| `prefix` arrows | move focus |
| `prefix` `Ctrl-arrows` | resize pane |
| `prefix` `z` | zoom pane |
| `prefix` `n` / `p` | next / previous window |
| `prefix` `0`–`9` | jump to the window with that number |
| `prefix` `[` | copy mode |
| `prefix` `,` | rename the window |
| `prefix` `$` | rename the session |
| `prefix` `d` | detach |
| `prefix` `prefix` | send the prefix to the pane |

On Linux, new panes and windows open in the current directory of the active pane. Elsewhere they reuse the directory that pane started in.

Copy mode works on the active pane and reaches back through its scrollback: `h j k l` / arrows or the mouse wheel to move, `g` / `G` for the oldest and newest line, `0` / `$` for the ends of a line, PageUp/PageDown to move by half a pane. `v` or space starts a selection that follows the text, `r` turns it into a rectangle, `y` or Enter yanks to the outer terminal clipboard (OSC 52), and `q` or Esc exits. Without a selection, `y` takes the whole line under the cursor. Full-screen programs have no scrollback, so only their screen can be copied.

The rename prompts take the new name on the status line: Enter accepts it, Esc cancels. Session names have to be unique.

## Mouse

Programs that turn on mouse reporting, such as `htop`, `vim` with `mouse=a` or `lazygit`, receive clicks, drags and the wheel. A click also focuses the pane under the pointer. In other full-screen programs the wheel sends arrow keys, and at a shell it scrolls the pane's history.

Muxbg takes over the mouse while attached. Most terminals still select text the usual way if you hold `Shift`.

## Configuration

Default path: `$XDG_CONFIG_HOME/muxbg/config.toml` (or the platform config directory). See `config/config.example.toml` for every option.

```toml
[general]
prefix = "C-b"
scrollback_lines = 10000

[holder]
ring_bytes = 4194304

[status]
enabled = true
left = "{session} {windows}"
right = "{host} {time}"

[keybinds]
detach = "d"
split-vertical = "%"
```

Status placeholders: `{session}`, `{window}`, `{window_index}`, `{windows}`, `{panes}`, `{time}`, `{host}`.

Key syntax: a single character, a named key (`Left`, `PageUp`, `F5`, `Space`, `Enter`, ...), optionally prefixed with `C-`, `M-` / `A-` and `S-` (for example `C-Left`, `M-1`).

The client watches the config file's modification time and reloads keybindings and the prefix while running.

## Files

- State: `$XDG_STATE_HOME/muxbg/state.toml` (`~/.local/state/muxbg/state.toml`)
- Logs: `$XDG_STATE_HOME/muxbg/logs/`
- Control socket: `$XDG_RUNTIME_DIR/muxbg/muxbg.sock`
- Holder sockets: `$XDG_RUNTIME_DIR/muxbg/panes/<pane-id>.sock`

`MUXBG_STATE_DIR` and `MUXBG_RUNTIME_DIR` override the state and runtime directories. Without `XDG_RUNTIME_DIR` (always the case on macOS) sockets go to `/tmp/muxbg-<uid>`. The server refuses a runtime directory that another user owns or can write to, and the client refuses a server run by another user.

For panes to survive a full logout (not just an SSH disconnect), keep the user manager alive:

```sh
loginctl enable-linger "$USER"
```

## Running under systemd

```sh
mkdir -p ~/.config/systemd/user
cp packaging/systemd/muxbg.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now muxbg
```

The unit looks for `muxbg-server` in `~/.local/bin`, `~/.cargo/bin` and `/usr/local/bin`. `Restart=on-failure` restarts the server after a crash, and `KillMode=process` leaves the holders running so the shells stay alive. If you installed an older unit, copy it again and run `systemctl --user daemon-reload`.

## Testing

```sh
cargo test --workspace
cargo run -p xtask
```

The holder integration test (`crates/muxbg-holder/tests/holder.rs`) runs on Unix: it starts a real holder with a PTY, disconnects the server side, reconnects and verifies that the output is replayed from the ring buffer.

Full-daemon chaos test on Linux:

```sh
bash scripts/chaos.sh
```

It starts a server in a temporary directory, creates a session, kills the server with `SIGKILL`, verifies the holder process is still alive, restarts the server, verifies the session is reconciled from state, that the replayed output sent nothing to the pane and that the foreground program was asked to redraw, attaches a client and checks that a click reaches the program, then cleans up.

Type-check the Unix code from any platform:

```sh
rustup target add x86_64-unknown-linux-gnu
cargo check --target x86_64-unknown-linux-gnu --workspace --all-targets
```

Fuzzing the VT parser:

```sh
cargo install cargo-fuzz
cargo fuzz run vt_parser
```

## Continuous integration

`.github/workflows/ci.yml` runs formatting, clippy, the layer check and the full test suite on Ubuntu, macOS and Windows, plus the holder and daemon chaos test on Ubuntu.

`.github/workflows/release.yml` builds the Linux x86_64 release tarball and publishes it to GitHub Releases when a `v*` tag is pushed. This is the asset the one-line Linux install downloads.

## Acceptance criteria

| Criterion | Status |
| --- | --- |
| `kill -9` server while `top` / `sleep` runs; processes survive, reattach shows the content | Holder survival and replay covered by the holder integration test and chaos script; manual TTY check recommended |
| SSH drop or client kill leaves the session intact | Client reconnect loop, holder independent of client |
| One pane crash only closes that pane | Separate holder per pane; server drops only the affected pane |
| `yes` / large file output keeps memory bounded | 4 MiB holder ring, bounded channels, capped scrollback, slow-subscriber eviction |
| Repeated server crashes reconcile correctly | State snapshot + atomic save + startup reconcile (reconcile unit tests, chaos script) |
| `vttest` and snapshot tests for vim, htop, less, fzf | Emulator unit tests cover the core sequences; running `vttest` on Linux is the next hardening step |
| Unicode: Vietnamese NFC/NFD, emoji, CJK widths | Wide-character and combining-mark handling with `unicode-width`, unit tested; IME testing with fcitx5/ibus still recommended |

## Current status

This is a working v1 core, not a finished product. The pure crates are covered by 265+ unit tests that run on every platform. The Unix daemon, holder and client compile cleanly for Linux, but they have to be exercised on Linux (the development environment used for this tree is Windows, where the daemon cannot run). See the acceptance table above and the chaos script.

The emulator is a deliberate subset of xterm: colors (16/256/truecolor), attributes, alternate screen, scroll regions, insert/delete, charsets, tabs, cursor save/restore, titles, OSC 52 clipboard, device status/attributes responses, bracketed paste, mouse reporting and synchronized updates. Sixel, Kitty graphics, hyperlinks and full DCS handling are out of scope for v1.

## License

MIT. See `LICENSE`.
