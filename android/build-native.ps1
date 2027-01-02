$ErrorActionPreference = "Stop"
$out = Join-Path $PSScriptRoot "app\src\main\jniLibs"
cargo ndk -t arm64-v8a -t armeabi-v7a -o $out rustc --release --no-default-features --features mobile --lib -- --crate-type=cdylib
