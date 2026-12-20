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

cleanup() {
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
    "$BIN/muxbg" server --foreground --socket "$SOCKET" >/dev/null 2>&1 &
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

"$BIN/muxbg" kill-session -t chaos --socket "$SOCKET"
echo "chaos test passed"
