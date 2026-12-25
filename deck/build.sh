#!/bin/bash
# Builds d3d9.dll for the Steam Deck on Linux: deck/build.sh <folder of llvm-mingw> [folder for the DLL]
# Needs Rust with the target x86_64-pc-windows-gnullvm, and llvm-mingw (ucrt) from github.com/mstorsjo/llvm-mingw.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$(realpath "$1")/bin:$PATH"
out=$(realpath "${2:-.}")
target=x86_64-pc-windows-gnullvm
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang AR_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-ar
# microseh uses __try.
export CFLAGS_x86_64_pc_windows_gnullvm=-fms-extensions
sep=$'\x1f'
export CARGO_ENCODED_RUSTFLAGS="-Ctarget-feature=+crt-static${sep}--remap-path-prefix=$HOME=~${sep}--remap-path-prefix=$PWD=dudx-fps"
cargo build --release --locked --package p101-host --features deck --target "$target"
cp "${CARGO_TARGET_DIR:-target}/$target/release/d3d9.dll" "$out/d3d9.dll"
sha256sum "$out/d3d9.dll"