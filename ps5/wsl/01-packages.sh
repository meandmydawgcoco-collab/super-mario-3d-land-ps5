#!/usr/bin/env bash
# 01-packages.sh: run as root inside WSL Ubuntu. The tools to build PS5_Vulkan's RADV (Mesa) and the PS5 payload SDK.
set -uo pipefail
log=$(cd "$(dirname "$0")" && pwd)/01.log
exec > >(tee "$log") 2>&1
. /etc/os-release; echo "== $PRETTY_NAME"
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y build-essential clang llvm lld llvm-dev libclang-dev \
    spirv-tools glslang-tools spirv-tools-dev spirv-tools-headers libdrm-dev bison flex python3 python3-pip python3-venv python3-mako python3-markupsafe python3-yaml \
    python3-packaging pkgconf cmake ninja-build meson git curl wget unzip tar rsync xz-utils ccache
v=$(llvm-config --version | cut -d. -f1); echo "== LLVM $v"
apt-get install -y libclc-$v-dev llvm-spirv-$v libllvmspirvlib-$v-dev
echo "== versions"
clang --version | head -1; meson --version; ninja --version; llvm-config --version
ls /usr/lib/llvm-*/ -d; dpkg -l | grep -E "libclc|spirv" | awk '{print $2, $3}'
echo "== done 01"
