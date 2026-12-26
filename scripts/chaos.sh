#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo build --workspace >/dev/null
BIN="$ROOT/target/debug"
TMP="$(mktemp -d)"
export MUXBG_STATE_DIR="$TMP/state"
export MUXBG_RUNTIME_DIR="$TMP/run"
SOCKET="$TMP/run/muxbg.sock"
SERVER=""
CLIENT=""
PROBE="$TMP/probe"
mkdir -p "$PROBE"

# The pane shell hands the terminal to a second process, like a shell running an editor.
cat >"$PROBE/shell.sh" <<PROBE_SHELL
#!/usr/bin/env bash
set -m
"$PROBE/app.sh"
PROBE_SHELL

# The app asks for the cursor position once, then records every answer and redraw signal.
cat >"$PROBE/app.sh" <<PROBE_APP
#!/usr/bin/env bash
trap 'echo winch >>"$PROBE/winch"' WINCH
ps -o pgid= -p \$\$ >"$PROBE/group"
ps -o pgid= -p \$PPID >"$PROBE/parent-group"
seq -f 'history-line-%g' 100
stty raw -echo
printf '\\033[?1000h\\033[?1006h'
printf '\\033[6n'
while true; do
    if IFS= read -r -s -n 1 -t 1 byte; then
        printf '%s' "\$byte" >>"$PROBE/input"
    elif [ \$? -le 128 ]; then
        exit 0  # the terminal is gone; a timeout or signal reports more than 128
    fi
done
PROBE_APP

chmod +x "$PROBE/shell.sh" "$PROBE/app.sh"
: >"$PROBE/input"
: >"$PROBE/winch"
printf '[general]\nshell = "%s"\n' "$PROBE/shell.sh" >"$TMP/config.toml"

count() {
    wc -c <"$1" | tr -d ' '
}

cleanup() {
    if [ -n "$CLIENT" ]; then
        kill "$CLIENT" 2>/dev/null || true
    fi
    if [ -n "$SERVER" ]; then
        kill "$SERVER" 2>/dev/null || true
    fi
    "$BIN/muxbg" kill-session -t chaos --socket "$SOCKET" >/dev/null 2>&1 || true
    pkill -f "muxbg-holder.*$TMP" >/dev/null 2>&1 || true
    rm -rf "$TMP"
}
trap cleanup EXIT

start_server() {
    rm -f "$SOCKET"
    "$BIN/muxbg" server --foreground --socket "$SOCKET" --config "$TMP/config.toml" >/dev/null 2>&1 &
    SERVER=$!
    for _ in $(seq 1 100); do
        if [ -S "$SOCKET" ]; then
            return 0
        fi
        sleep 0.05
    done
    echo "server did not start" >&2
    return 1
}

echo "starting server"
start_server
"$BIN/muxbg" new -s chaos --socket "$SOCKET" >/dev/null
HOLDERS_BEFORE="$(pgrep -f "muxbg-holder.*$TMP" | sort | tr '\n' ' ')"
if [ -z "$HOLDERS_BEFORE" ]; then
    echo "no holder process found" >&2
    exit 1
fi
echo "holders: $HOLDERS_BEFORE"

sleep 2
if [ "$(cat "$PROBE/group")" = "$(cat "$PROBE/parent-group")" ]; then
    echo "probe did not get its own process group" >&2
    exit 1
fi
INPUT_BEFORE="$(count "$PROBE/input")"
WINCH_BEFORE="$(count "$PROBE/winch")"
if [ "$INPUT_BEFORE" -eq 0 ]; then
    echo "the live cursor query was not answered" >&2
    exit 1
fi

echo "killing server with SIGKILL"
kill -9 "$SERVER"
wait "$SERVER" 2>/dev/null || true
SERVER=""
sleep 0.5

for pid in $HOLDERS_BEFORE; do
    if ! kill -0 "$pid" 2>/dev/null; then
        echo "holder $pid died together with the server" >&2
        exit 1
    fi
done
echo "holders survived the server kill"

echo "restarting server"
start_server
"$BIN/muxbg" ls --socket "$SOCKET" | grep -q chaos
HOLDERS_AFTER="$(pgrep -f "muxbg-holder.*$TMP" | sort | tr '\n' ' ')"
if [ "$HOLDERS_BEFORE" != "$HOLDERS_AFTER" ]; then
    echo "holder set changed: $HOLDERS_BEFORE -> $HOLDERS_AFTER" >&2
    exit 1
fi
echo "session reconciled with the same holders"

sleep 2
if [ "$(count "$PROBE/input")" -ne "$INPUT_BEFORE" ]; then
    echo "replayed output was answered again: $(od -c "$PROBE/input")" >&2
    exit 1
fi
echo "replay sent nothing to the pane"
if [ "$(count "$PROBE/winch")" -le "$WINCH_BEFORE" ]; then
    echo "the foreground program was not asked to redraw" >&2
    exit 1
fi
echo "foreground program was asked to redraw"

echo "clicking in an attached client"
mkfifo "$TMP/keys"
TERM=xterm-256color script -qfc \
    "stty cols 80 rows 24; exec '$BIN/muxbg' attach -t chaos --socket '$SOCKET'" \
    /dev/null <"$TMP/keys" >"$TMP/client.log" 2>&1 &
CLIENT=$!
exec 3>"$TMP/keys"
sleep 2
printf '\033[<0;5;3M\033[<0;5;3m' >&3
sleep 1
if ! grep -qF '[<0;5;3M' "$PROBE/input"; then
    echo "the click did not reach the program: $(od -c "$PROBE/input")" >&2
    tail -c 500 "$TMP/client.log" | od -c >&2
    exit 1
fi
echo "click reached the program"

echo "copying the oldest line of history"
printf '\002[' >&3
sleep 1
printf 'g' >&3
sleep 1
printf 'y' >&3
sleep 1
# OSC 52 carries the yanked text in base64; this is "history-line-1".
if ! grep -qaF 'aGlzdG9yeS1saW5lLTE=' "$TMP/client.log"; then
    echo "copy mode did not yank the first line of history" >&2
    tail -c 800 "$TMP/client.log" | od -c >&2
    exit 1
fi
echo "copy mode reached the history"

echo "renaming the session"
printf '\002$' >&3
sleep 1
printf 'renamed\r' >&3
sleep 1
if ! "$BIN/muxbg" ls --socket "$SOCKET" | grep -q renamed; then
    echo "the session was not renamed" >&2
    exit 1
fi
echo "session renamed"
exec 3>&-

"$BIN/muxbg" kill-session -t renamed --socket "$SOCKET"
echo "chaos test passed"
