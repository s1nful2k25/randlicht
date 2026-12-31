#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="$PWD/target"
for arch in aarch64 x86_64; do
    cargo build --locked --release --target "$arch-apple-darwin"
done
app="dist/Randlicht.app"
binary="$app/Contents/MacOS/Randlicht"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp NOTICE.txt README.md "$app/Contents/Resources/"
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
sed "s/@VERSION@/$version/g" macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
lipo -create target/{aarch64,x86_64}-apple-darwin/release/randlicht -output "$binary"
lipo -verify_arch arm64 x86_64 "$binary"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose "$app"
"$binary" --help
ditto -c -k --sequesterRsrc --keepParent "$app" dist/Randlicht-macOS-Universal.zip
shasum -a 256 dist/Randlicht-macOS-Universal.zip
