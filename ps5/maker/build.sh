#!/bin/bash
# build.sh: Make-PS5-game-file.exe, in Git Bash. Needs MinGW's gcc and Rust. First ps5-native-tool (C++, GPL-3), which goes inside it.
set -e
cd "$(dirname "$0")"; mkdir -p obj
for f in zlib/*.c; do gcc -O2 -c "$f" -o "obj/$(basename "$f" .c).o"; done
g++ -std=c++20 -O2 -static -s -I zlib native/*.cpp obj/*.o -o ps5-native-tool.exe
home=$(cygpath -w "$HOME")
RUSTFLAGS="--remap-path-prefix=$home\\.cargo=/cargo --remap-path-prefix=$home=/home" cargo build --release --target-dir "${TARGET:-target}"
