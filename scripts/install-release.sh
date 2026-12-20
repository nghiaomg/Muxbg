#!/bin/sh
set -eu

REPO="nghiaomg/Muxbg"
BASE_URL="${MUXBG_RELEASE_URL:-https://github.com/$REPO/releases/latest/download}"

fail() {
    printf 'muxbg: %s\n' "$*" >&2
    exit 1
}

detect_target() {
    os="$(uname -s 2>/dev/null || true)"
    arch="$(uname -m 2>/dev/null || true)"
    case "$arch" in
        x86_64|amd64) arch_part="x86_64" ;;
        aarch64|arm64) arch_part="aarch64" ;;
        *) fail "unsupported architecture: ${arch:-unknown}" ;;
    esac
    case "$os" in
        Linux) os_part="unknown-linux-gnu" ;;
        Darwin) os_part="apple-darwin" ;;
        *) fail "unsupported operating system: ${os:-unknown}" ;;
    esac
    printf '%s-%s' "$arch_part" "$os_part"
}

default_bin_dir() {
    if [ "$(id -u 2>/dev/null || printf '0')" = "0" ] && [ -d /usr/local/bin ] && [ -w /usr/local/bin ]; then
        printf '/usr/local/bin'
    else
        [ -n "${HOME:-}" ] || fail "HOME is not set; set MUXBG_BIN_DIR"
        printf '%s/.local/bin' "$HOME"
    fi
}

fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$1" -o "$2"
    elif command -v wget >/dev/null 2>&1; then
        wget -q "$1" -O "$2"
    else
        return 127
    fi
}

install_binary() {
    if command -v install >/dev/null 2>&1; then
        install -m 0755 "$1" "$2"
    else
        cp "$1" "$2"
        chmod 0755 "$2"
    fi
}

verify_checksum() {
    if [ -f "$TMP/$ASSET.sha256" ]; then
        if command -v sha256sum >/dev/null 2>&1; then
            (cd "$TMP" && sha256sum -c "$ASSET.sha256") >/dev/null 2>&1 || fail "checksum verification failed"
        elif command -v shasum >/dev/null 2>&1; then
            (cd "$TMP" && shasum -a 256 -c "$ASSET.sha256") >/dev/null 2>&1 || fail "checksum verification failed"
        fi
    fi
}

print_success() {
    version="$1"
    location="$2"
    path_state="$3"
    accent=""
    bold=""
    green=""
    dim=""
    reset=""
    if [ -t 1 ]; then
        accent="$(printf '\033[36m')"
        bold="$(printf '\033[1m')"
        green="$(printf '\033[32m')"
        dim="$(printf '\033[2m')"
        reset="$(printf '\033[0m')"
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

TARGET="${MUXBG_TARGET:-$(detect_target)}"
ASSET="muxbg-$TARGET.tar.gz"
BIN_DIR="${MUXBG_BIN_DIR:-$(default_bin_dir)}"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/muxbg.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT HUP INT TERM

if fetch "$BASE_URL/$ASSET" "$TMP/$ASSET" 2>/dev/null; then
    if fetch "$BASE_URL/$ASSET.sha256" "$TMP/$ASSET.sha256" 2>/dev/null; then
        verify_checksum
    fi
    tar -xzf "$TMP/$ASSET" -C "$TMP" || fail "failed to extract $ASSET"
    mkdir -p "$BIN_DIR"
    for binary in muxbg muxbg-server muxbg-holder; do
        if [ -f "$TMP/$binary" ]; then
            install_binary "$TMP/$binary" "$BIN_DIR/$binary"
        fi
    done
else
    if command -v cargo >/dev/null 2>&1; then
        printf 'No prebuilt binary for %s, building from source with cargo...\n' "$TARGET"
        for package in muxbg muxbg-server muxbg-holder; do
            cargo install --git "https://github.com/$REPO" --branch main --locked "$package"
        done
        BIN_DIR="${CARGO_HOME:-$HOME/.cargo}/bin"
    else
        fail "no prebuilt binary for $TARGET and cargo is not available; install Rust from https://rustup.rs or build from a source checkout"
    fi
fi

VERSION=""
if [ -x "$BIN_DIR/muxbg" ]; then
    VERSION="$("$BIN_DIR/muxbg" --version 2>/dev/null | awk '{print $2}')" || VERSION=""
fi
case ":${PATH:-}:" in
    *":$BIN_DIR:"*) PATH_STATE="ready" ;;
    *) PATH_STATE="add $BIN_DIR to PATH" ;;
esac
print_success "${VERSION:-unknown}" "$BIN_DIR" "$PATH_STATE"
