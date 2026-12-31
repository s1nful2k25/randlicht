#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ "$(uname -s)" != Darwin ]; then
  echo "Dieses Skript ist für macOS."
  exit 1
fi
if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
  . "$HOME/.cargo/env"
fi
if ! command -v cargo >/dev/null 2>&1 || ! xcrun --find clang >/dev/null 2>&1; then
  echo "Zum Bauen werden Rust (https://rustup.rs) und die Xcode Command Line Tools benötigt."
  echo "Die Anleitung steht in README.md."
  exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="$PWD/target"
cargo build --locked --release
cp target/release/randlicht ./Randlicht
exec ./Randlicht "$@"
