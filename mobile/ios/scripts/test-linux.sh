#!/bin/sh
# Tests the Swift wrapper against the real engine on Linux, in Docker (works from Windows):
#   sh mobile/ios/scripts/test-linux.sh
set -e
cd "$(dirname "$0")/../../.."
MSYS_NO_PATHCONV=1 docker run --rm -v "$(pwd):/src" -v llstudio-cargo:/usr/local/cargo/registry \
  -v llstudio-target-swift:/target -w /src swift:6.0-jammy sh -c '
    set -e
    apt-get update -qq >/dev/null && apt-get install -y -qq curl build-essential pkg-config >/dev/null
    [ -x "$HOME/.cargo/bin/cargo" ] || curl -sSf https://sh.rustup.rs | sh -s -- -y -q >/dev/null
    . "$HOME/.cargo/env"
    cd mobile/core && CARGO_TARGET_DIR=/target cargo rustc --release --lib --crate-type staticlib -q
    mkdir -p /tmp/core && cp /target/release/liblabelcore.a /tmp/core/
    cd ../ios && LABELCORE_DIR=/tmp/core swift test --scratch-path /tmp/swift-build 2>&1 | tail -15'
