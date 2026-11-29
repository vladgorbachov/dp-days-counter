#!/bin/sh
# Rebuild the per-user Swiss C NSIS Setup on Linux (mingw-w64 + nsis).
set -eu
ROOT="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc}"
cd "$ROOT"
cargo build --release --target x86_64-pc-windows-gnu
mkdir -p "$ROOT/release"
makensis -DAPP_VERSION=2.1.2 \
  -DDIST_DIR="$ROOT/target/x86_64-pc-windows-gnu/release" \
  -DOUT_FILE="$ROOT/release/DP-Days-Counter-Setup-2.1.2.exe" \
  "$ROOT/packaging/installer.nsi"
sha256sum "$ROOT/release/DP-Days-Counter-Setup-2.1.2.exe"
