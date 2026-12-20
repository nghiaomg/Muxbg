#!/usr/bin/env bash
set -euo pipefail

PREFIX="${MUXBG_PREFIX:-$HOME/.local}"
BIN_DIR="${MUXBG_BIN_DIR:-$PREFIX/bin}"
PROFILE="release"

usage() {
    echo "usage: $0 [--prefix DIR] [--bin-dir DIR] [--debug]"
}

print_success() {
    local version="$1"
    local location="$2"
    local path_state="$3"
    local accent="" bold="" green="" dim="" reset=""
    if [ -t 1 ]; then
        accent=$'\033[36m'
        bold=$'\033[1m'
        green=$'\033[32m'
        dim=$'\033[2m'
        reset=$'\033[0m'
    fi
    printf '\n'
    printf '  %s╭──────────────────────────────────────────╮%s\n' "$accent" "$reset"
    printf '  %s│%s  %s▐█▛%s  %smuxbg%s                              %s│%s\n' "$accent" "$reset" "$green" "$reset" "$bold" "$reset" "$accent" "$reset"
    printf '  %s│%s       %sresilient terminal multiplexer%s     %s│%s\n' "$accent" "$reset" "$dim" "$reset" "$accent" "$reset"
    printf '  %s╰──────────────────────────────────────────╯%s\n' "$accent" "$reset"
    printf '     %s%-8s%s  %s\n' "$dim" "version" "$reset" "$version"
    printf '     %s%-8s%s  %s\n' "$dim" "path" "$reset" "$location"
    printf '     %s%-8s%s  muxbg · muxbg-server · muxbg-holder\n' "$dim" "binaries" "$reset"
    printf '     %s%-8s%s  %s\n' "$dim" "shell" "$reset" "$path_state"
    printf '\n     %s$%s %smuxbg%s\n\n' "$green" "$reset" "$bold" "$reset"
}

while [ $# -gt 0 ]; do
    case "$1" in
        --prefix)
            PREFIX="$2"
            BIN_DIR="$PREFIX/bin"
            shift 2
            ;;
        --bin-dir)
            BIN_DIR="$2"
            shift 2
            ;;
        --debug)
            PROFILE="debug"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "unknown option: $1" >&2
            usage
            exit 1
            ;;
    esac
done

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [ "$PROFILE" = "release" ]; then
    cargo build --release --workspace
else
    cargo build --workspace
fi

mkdir -p "$BIN_DIR"
for binary in muxbg muxbg-server muxbg-holder; do
    install -m 0755 "target/$PROFILE/$binary" "$BIN_DIR/$binary"
done

VERSION="$("$BIN_DIR/muxbg" --version 2>/dev/null | awk '{print $2}')"
case ":$PATH:" in
    *":$BIN_DIR:"*) PATH_STATE="ready" ;;
    *) PATH_STATE="add $BIN_DIR to PATH" ;;
esac
print_success "${VERSION:-unknown}" "$BIN_DIR" "$PATH_STATE"
