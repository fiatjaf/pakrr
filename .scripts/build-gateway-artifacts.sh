#!/usr/bin/env bash
#
# Build and package the pakrr-gateway binary for one Rust target.
#
# Usage: .scripts/build-gateway-artifacts.sh <rust-target> <platform>
#   e.g. .scripts/build-gateway-artifacts.sh x86_64-unknown-linux-musl linux-amd64
#
# The target must be buildable on the current host (use the matching OS/arch)
# and installed via rustup.

set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "usage: $0 <rust-target> <platform>" >&2
    exit 1
fi

TARGET=$1
PLATFORM=$2

VERSION=$(cargo pkgid -p pakrr-gateway | sed 's/.*#//;s/.*@//')
ARTIFACTS_DIR=target/github-release
ARCHIVE_NAME="pakrr-gateway-v${VERSION}-${PLATFORM}"
STAGING_DIR="$ARTIFACTS_DIR/$ARCHIVE_NAME"
BINARY_NAME=pakrr-gateway
if [[ "$TARGET" == *-windows-* ]]; then
    BINARY_NAME=pakrr-gateway.exe
fi

mkdir -p "$ARTIFACTS_DIR"
rm -rf "$STAGING_DIR" "$ARTIFACTS_DIR/$ARCHIVE_NAME.tar.gz"

# Linking with a system musl-gcc can produce a static-PIE binary with a
# PT_INTERP pointing at the musl loader, which crashes on startup when no
# matching loader is installed. Build a plain static executable instead.
if [[ "$TARGET" == *-linux-musl ]]; then
    export RUSTFLAGS="${RUSTFLAGS:-} -C relocation-model=static -C link-arg=-no-pie"
fi

echo "Building pakrr-gateway for $TARGET"
cargo build -p pakrr-gateway --release --locked --target "$TARGET"

mkdir -p "$STAGING_DIR"
cp "target/$TARGET/release/$BINARY_NAME" "$STAGING_DIR/"
tar -C "$ARTIFACTS_DIR" -czf "$ARTIFACTS_DIR/$ARCHIVE_NAME.tar.gz" "$ARCHIVE_NAME"
rm -rf "$STAGING_DIR"

ls -lh "$ARTIFACTS_DIR/$ARCHIVE_NAME.tar.gz"
