#!/usr/bin/env sh
set -e
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
cargo ndk -t arm64-v8a -t armeabi-v7a -o "$SCRIPT_DIR/app/src/main/jniLibs" rustc --release --no-default-features --features mobile --lib -- --crate-type=cdylib
