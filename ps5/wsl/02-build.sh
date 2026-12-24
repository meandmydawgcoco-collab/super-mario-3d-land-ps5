#!/usr/bin/env bash
# 02-build.sh: run as the normal Linux user inside WSL Ubuntu. Fetches PS5_Vulkan, its Mesa fork and its payload
# SDK fork (mihawk-99, GPL-3.0-or-later / MIT) into ~/ps5vk and builds RADV for the PS5 (release, no debug checks).
set -euo pipefail
log=$(cd "$(dirname "$0")" && pwd)/02.log
exec > >(tee "$log") 2>&1
mkdir -p ~/ps5vk && cd ~/ps5vk
for r in PS5_Vulkan PS5_Mesa PS5_PayloadSDK; do
    [ -d $r/.git ] || git clone --filter=blob:none https://github.com/mihawk-99/$r.git
    git -C $r fetch -q origin || true
done
# Mesa wants a newer meson than some Ubuntu releases carry: one of our own, with Mesa's generator modules
if ! python3 - <<'PY'
import subprocess,sys
v=subprocess.run(['meson','--version'],capture_output=True,text=True).stdout.strip().split('.')
sys.exit(0 if [int(x) for x in v[:2]]>=[1,4] else 1)
PY
then
    python3 -m venv ~/ps5vk/venv && ~/ps5vk/venv/bin/pip -q install meson ninja mako markupsafe pyyaml packaging
    export PATH=~/ps5vk/venv/bin:$PATH
fi
echo "== meson $(meson --version), ninja $(ninja --version)"
cd PS5_Vulkan
echo "== deps"; bash tools/setup-native-dependencies.sh
echo "== radv (release)"; bash tools/build-radv.sh release
ls -la .deps/native/radv-release/lib/
echo "== done 02"
