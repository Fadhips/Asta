#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked
version=$(awk -F '"' '/^version =/{print $2; exit}' Cargo.toml)
arch=$(dpkg --print-architecture)
stage=$(mktemp -d)
chmod 755 "$stage"
trap 'rm -r "$stage"' EXIT
id=io.github.Fadhips.Asta
mkdir -p dist "$stage/DEBIAN"
install -Dm755 target/release/asta "$stage/usr/bin/asta"
install -Dm644 packaging/$id.desktop "$stage/usr/share/applications/$id.desktop"
install -Dm644 assets/asta.png "$stage/usr/share/icons/hicolor/256x256/apps/$id.png"
desktop-file-validate "$stage/usr/share/applications/$id.desktop"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: asta-browser
Version: $version
Architecture: $arch
Maintainer: Fadhips <233325333+Fadhips@users.noreply.github.com>
Section: web
Priority: optional
Depends: libc6 (>= 2.34), libgtk-4-1 (>= 4.8), libglib2.0-0t64, libwebkitgtk-6.0-4
Description: Asta lightweight web browser for Linux Mint
CONTROL
dpkg-deb --root-owner-group --build "$stage" "dist/asta-browser_${version}_${arch}.deb"
