#!/usr/bin/env sh
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$SCRIPT_DIR/Frameworks"
HEADERS_DIR="$SCRIPT_DIR/AccuGB/Headers"

mkdir -p "$OUT_DIR" "$HEADERS_DIR"
cp "$REPO_ROOT/include/accugb.h" "$HEADERS_DIR/accugb.h"

cargo rustc --manifest-path "$REPO_ROOT/Cargo.toml" --target aarch64-apple-ios --release --no-default-features --features mobile --lib -- --crate-type=staticlib
cargo rustc --manifest-path "$REPO_ROOT/Cargo.toml" --target aarch64-apple-ios-sim --release --no-default-features --features mobile --lib -- --crate-type=staticlib

rm -rf "$OUT_DIR/AccuGBCore.xcframework"
xcodebuild -create-xcframework \
    -library "$REPO_ROOT/target/aarch64-apple-ios/release/libaccugb.a" \
    -headers "$HEADERS_DIR" \
    -library "$REPO_ROOT/target/aarch64-apple-ios-sim/release/libaccugb.a" \
    -headers "$HEADERS_DIR" \
    -output "$OUT_DIR/AccuGBCore.xcframework"
