#!/usr/bin/env bash
# 03-link.sh <ss|dt>: inside WSL, as the normal user. Links Zakuro's PS5 core + ps5/src/entry.c with PS5_Vulkan's
# RADV the way its own tools/build-radv-title.sh links a title, and makes a signed fake-self app folder:
#   ps5-port/ps5/out/app-<id>/{eboot.bin, sce_sys/param.json, sce_module/libc.prx}
set -euo pipefail
game=${1:?ss or dt}
win=$(cd "$(dirname "$0")/../.." && pwd)
case $game in
    ss) id=PPSA93160; core=$win/target-ss-std/x86_64-unknown-freebsd/release/libzakuro_ps5.a; pkg=$win/ps5/package/sticker-star/PPSA93160 ;;
    dt) id=PPSA93170; core=$win/target-dt-std/x86_64-unknown-freebsd/release/libzakuro_ps5.a; pkg=$win/ps5/package/dream-team/PPSA93170 ;;
    3dl) id=PPSA93190; core=$win/target-3dl-std/x86_64-unknown-freebsd/release/libzakuro_ps5.a; pkg=$win/ps5/package/3d-land/PPSA93190 ;;
esac
log=$win/ps5/wsl/03-$game.log
exec > >(tee "$log") 2>&1
root=~/ps5vk/PS5_Vulkan
sdk_root=$root/.deps/native/ps5-payload-sdk
native=$root/tooling/native
archive=$root/.deps/native/radv-release/lib/libvulkan_radeon.ps5.a
work=~/ps5vk/link-$game
mkdir -p "$work/obj" "$work/stubs" "$root/build/host"
cc() { PS5_PAYLOAD_SDK="$sdk_root" sh "$root/tooling/prospero-clang18" "$@"; }
zlib_root=$root/.deps/native/zlib/root; zlib_archive=$(find "$zlib_root" -name libz.a -print -quit)
tool=$root/build/host/ps5-native-tool
[[ -x $tool ]] || clang++ -std=c++20 -O2 -I "$zlib_root/usr/include" "$native/native_app_builder.cpp" \
    "$native/self_container.cpp" "$native/elf_object.cpp" "$native/sce_module_writer.cpp" "$zlib_archive" -o "$tool"
[[ -f $root/runtime/libc.prx ]] || bash "$root/tools/rebuild-libc.sh"
echo "== compile"
printf '#define ZAKURO_PS5_TITLE_ID "%s"\n' $id > "$work/title.h"
cc -std=c11 -O2 -DZAKURO_PS5_RADV_SDK -ffile-prefix-map=$win=/ps5 -include "$work/title.h" -c $win/ps5/src/entry.c -o "$work/obj/entry.o"
cc -std=c++20 -O2 -fno-exceptions -fno-rtti -c "$native/app_crt.cpp" -o "$work/obj/app_crt.o"
cc -std=c++20 -O2 -fno-exceptions -fno-rtti -c "$native/app_cpp_runtime.cpp" -o "$work/obj/app_cpp_runtime.o"
stub() {
    cc -std=c11 -O2 -fPIC -c "$root/$2" -o "$work/obj/$1_stub.o"
    "$sdk_root/bin/prospero-lld" --shared -soname "$1.prx" -o "$work/stubs/$1.so" "$work/obj/$1_stub.o"
}
stub libSceAgc vendor/ps5/sdk/stubs/agc_canary_link_stub.c
stub libSceAgcDriver vendor/ps5/sdk/stubs/agc_driver_canary_link_stub.c
echo "== link"
# the Rust library's file details and folder listings go thru entry.c's translators (FreeBSD 12 layouts from the PS5's 11)
llvm-objcopy --redefine-sym stat=zakuro_stat12_stat --redefine-sym lstat=zakuro_stat12_lstat \
    --redefine-sym fstat=zakuro_stat12_fstat --redefine-sym readdir=zakuro_dirent12_readdir "$core" "$work/core.a"
core=$work/core.a
# the game's own code when the player compiled it (04-game-code.sh), else empty tables: it runs in the interpreter
game_code=$win/ps5/out/game-code-$game/code/librecomp.a
if [ -z "${NO_GAME_CODE:-}" ] && [ -f "$game_code" ]; then echo "linking in the game's code"; else
    cc -std=c11 -O2 -fPIC -c $win/ps5/src/no-game-code.c -o "$work/obj/no-game-code.o"; game_code=$work/obj/no-game-code.o; fi
source "$root/tools/radv-link.sh"
radv_link_recipe "$root" "$sdk_root" "$archive"
"$sdk_root/bin/prospero-lld" "${radv_linker_script[@]}" --eh-frame-hdr "${radv_link_flags[@]}" \
    --version-script "$win/ps5/wsl/app-symbols.map" --exclude-libs=ALL -e _start -o "$work/llvm-pie.elf" \
    "$work/obj/app_crt.o" "$work/obj/app_cpp_runtime.o" "$work/obj/entry.o" "$core" "$game_code" \
    "$work/stubs/libSceAgc.so" "$work/stubs/libSceAgcDriver.so" "${radv_link_inputs[@]}" \
    --as-needed "$sdk_root"/target/lib/*.so
"$sdk_root/bin/llvm-strip" --strip-debug "$work/llvm-pie.elf" 2>/dev/null || true
"$tool" link --in "$work/llvm-pie.elf" --out "$work/eboot.elf" --stub-dir "$sdk_root/target/lib" \
    --stub "$work/stubs/libSceAgc.so" --stub "$work/stubs/libSceAgcDriver.so" \
    --module-sdk 0x02000009 --companion-sdk 0x08050001 --file-name eboot.elf
app=$win/ps5/out/app-$id
rm -rf "$app"; mkdir -p "$app/sce_sys" "$app/sce_module"
"$tool" self --sign --in "$work/eboot.elf" --out "$app/eboot.bin" --magic 0x1D3D154F
cp "$pkg/sce_sys/param.json" "$pkg/sce_sys/icon0.png" "$app/sce_sys/"
cp "$root/runtime/libc.prx" "$app/sce_module/libc.prx"
ls -la "$app" "$app/eboot.bin"
echo "== done 03 $game"
