#!/usr/bin/env bash
# build-core.sh <zakuro-src folder> <out dir>: Zakuro's core as a PS5 static library, on Windows (Git Bash).
# Needs: rustup target x86_64-unknown-freebsd, rust-src, VS 2022 Build Tools' clang, the SDK in ../sdk-bin.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -W)
src=${1:?zakuro-src folder}; out=${2:?out dir}
llvm="/c/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools/Llvm/x64/bin"
# or the LLVM release (llvm.org) when Visual Studio's clang isn't installed
[ -x "$llvm/clang.exe" ] || llvm="/c/Program Files/LLVM/bin"
win="$here/../sdk-bin/ps5-payload-sdk/win"
export PATH="$llvm:$PATH" RUSTC_BOOTSTRAP=1
# no paths from this PC in the output: the source, Cargo's downloads, Rust's own library, and C code from build scripts
home=$(cygpath -w "$HOME"); srcw=$(cygpath -w "$src"); sysroot=$(rustc --print sysroot)
maps="--remap-path-prefix=$srcw=/zakuro --remap-path-prefix=$home\\.cargo=/cargo --remap-path-prefix=$sysroot=/rust --remap-path-prefix=$home=/home"
export CARGO_TARGET_X86_64_UNKNOWN_FREEBSD_RUSTFLAGS="-Zhas-thread-local=no $maps"
export CFLAGS_x86_64_unknown_freebsd="-ffile-prefix-map=$srcw=/zakuro -ffile-prefix-map=$home=/home"
export CC_x86_64_unknown_freebsd="$win/prospero-clang.cmd" CXX_x86_64_unknown_freebsd="$win/prospero-clang++.cmd" AR_x86_64_unknown_freebsd=llvm-ar
cd "$src"
# the tree's zakuro-ps5 crate (the core w/ the remaster) when it has one, else the core alone
if [ -d "$src/crates/zakuro-ps5" ]; then package="-p zakuro-ps5 --lib --crate-type staticlib"
else package="-p zakuro-core --lib --crate-type staticlib --features ${FEATURES:-ps5}"; fi
cargo rustc -Zbuild-std=std,panic_unwind --target x86_64-unknown-freebsd --release --target-dir "$out" \
    $package
