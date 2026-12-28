#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
cargo build --release --locked --target "$target"
version=$(awk -F '"' '/^version =/{print $2; exit}' Cargo.toml)
mkdir -p dist
loader=$(find "target/$target/release/build" -path '*/webview2-com-sys*/out/x64/WebView2Loader.dll' -print -quit)
cp "$loader" "target/$target/release/WebView2Loader.dll"
makensis -V2 -DVERSION="$version" packaging/windows.nsi
