#!/bin/bash
# 04-game-code.sh ss|dt: compiles the game's code (3dsrecomp port's C, in ps5/out/game-code-<game>/code) for the PS5
# into librecomp.a there, which 03-link.sh links into that player's own eboot.bin. It's the game's code: never shared.
set -e
game=$1; win=$(cd "$(dirname "$0")/../.." && pwd)
sdk=$HOME/ps5vk/PS5_Vulkan/.deps/native/ps5-payload-sdk
code=$win/ps5/out/game-code-$game/code
work=$HOME/ps5vk/game-code-$game; mkdir -p "$work"; rm -f "$work"/*.o
cd "$code"
jobs=${JOBS:-$(( $(nproc) > 2 ? $(nproc) - 1 : 1 ))}  # JOBS=n uses fewer cores (less memory)
echo "compiling $(ls *.c | wc -l) files on $jobs cores"
ls -S *.c | xargs -P "$jobs" -I{} sh -c '"$0/bin/prospero-clang" -O2 -ffp-contract=off -fno-math-errno -w -fPIC -fvisibility=hidden -ffile-prefix-map="$1"=/game -I . -c "{}" -o "$2/$(basename {} .c).o" || echo "FAILED {}"' "$sdk" "$code" "$work"
"$sdk/bin/llvm-ar" rcs "$work/librecomp.a" "$work"/*.o
cp "$work/librecomp.a" "$code/librecomp.a"
echo "done: $(du -h "$code/librecomp.a" | cut -f1)"
