#!/bin/sh
# Builds the Rust engine for iPhone and the simulator and packs it as
# build/core/LabelCore.xcframework (macOS with Xcode), or only the device library
# build/core/liblabelcore.a on other systems (enough for xtool).
set -e
cd "$(dirname "$0")/.."
ROOT=$(cd ../.. && pwd)
OUT=build/core
mkdir -p "$OUT"
rustup target add aarch64-apple-ios aarch64-apple-ios-sim >/dev/null
for T in aarch64-apple-ios aarch64-apple-ios-sim; do
  (cd ../core && CARGO_TARGET_DIR="$ROOT/target/ios" cargo rustc --release --lib --target $T --crate-type staticlib)
done
cp "$ROOT/target/ios/aarch64-apple-ios/release/liblabelcore.a" "$OUT/liblabelcore.a"
if command -v xcodebuild >/dev/null; then
  rm -rf "$OUT/LabelCore.xcframework"
  xcodebuild -create-xcframework \
    -library "$ROOT/target/ios/aarch64-apple-ios/release/liblabelcore.a" \
    -library "$ROOT/target/ios/aarch64-apple-ios-sim/release/liblabelcore.a" \
    -output "$OUT/LabelCore.xcframework"
fi
echo "Engine in $OUT"
