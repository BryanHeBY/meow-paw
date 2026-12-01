#!/usr/bin/env bash
# Inspect an already-built ARM package. This job never re-runs the producer.
set -euo pipefail

[[ ${GITHUB_ACTIONS:-} == true && $(uname -m) == aarch64 ]] || {
  echo 'The disposable AArch64 Actions runner is required' >&2; exit 1;
}
: "${RUNNER_TEMP:?}" "${PAW_EXPECTED_SHA:?}" "${PAW_EXPECTED_CORE:?}"
smoke_core=${PAW_SMOKE_BUNDLED_CORE:-false}
[[ $smoke_core == true || $smoke_core == false ]]
repo=$(git rev-parse --show-toplevel)
cd "$repo"
work=$(mktemp -d "$RUNNER_TEMP/paw-arm-gui.XXXXXXXX")
root="$work/root"
mkdir -p "$root" "$work/stage" "$work/gnupg"
chmod 700 "$work/gnupg"
producer="$RUNNER_TEMP/paw-arch-artifact"
grep -Fxq "paw=$PAW_EXPECTED_SHA" "$producer/BUILD-INFO.txt"
grep -Fxq "core=$PAW_EXPECTED_CORE" "$producer/BUILD-INFO.txt"
mapfile -t packages < <(find "$producer" -maxdepth 1 -type f -name 'meow-paw-*-aarch64.pkg.tar.zst' -printf '%f\n')
[[ ${#packages[@]} -eq 1 ]]
package=${packages[0]}
(cd "$producer"; sha256sum --strict --check SHA256SUMS; sha256sum "$package")
cat "$producer/BUILD-INFO.txt"
cp "$producer/$package" "$work/stage/"

# shellcheck source=packaging/arch/bootstrap-ci.sh
source "$repo/packaging/arch/bootstrap-ci.sh"
bootstrap_arch_arm_root
echo "consumer_arch_rootfs_sha256=$image_sha"
sudo install -Dm644 "$work/stage/$package" "$root/gui-smoke/$package"
sudo install -Dm644 packaging/arch/installed-gui-smoke.py "$root/gui-smoke/installed-gui-smoke.py"
sudo install -Dm644 tools/x11_smoke.py "$root/gui-smoke/x11_smoke.py"
archrun pacman -Qip "/gui-smoke/$package"
archrun bsdtar -xOf "/gui-smoke/$package" .PKGINFO > "$work/pkginfo"
grep -Fxq 'pkgname = meow-paw' "$work/pkginfo"
grep -Fxq 'arch = aarch64' "$work/pkginfo"
sed -n 's/^depend = //p' "$work/pkginfo" > "$work/depends"
mapfile -t depends < "$work/depends"
test "${#depends[@]}" -gt 0
# Current producer uses unversioned names. Reject a future incompatible
# metadata format rather than pass arbitrary strings to pacman.
for dep in "${depends[@]}"; do [[ $dep =~ ^[A-Za-z0-9][A-Za-z0-9._+-]*$ ]]; done
archrun pacman -Syu --needed --noconfirm --ignore linux-aarch64 \
  "${depends[@]}" mesa vulkan-swrast vulkan-tools xorg-server-xvfb xorg-xauth xdotool ttf-dejavu python
archrun useradd --create-home --shell /bin/bash smoke

# Finish the installed package check and use X11 in a stricter namespace:
# no external interface, devices, host user sockets or producer credentials.
sudo unshare --fork --pid --ipc --uts --mount --net --propagation private \
  bash --noprofile --norc -se -- "$root" "$package" "$smoke_core" <<'PRIVATE'
set -euo pipefail
root=$1 package=$2 smoke_core=$3
ip link set lo up
[[ $(ip -o link show | wc -l) -eq 1 ]]
mount -t proc proc "$root/proc"
mount -t tmpfs -o mode=755,nosuid,nodev tmpfs "$root/run"
mount -t tmpfs -o mode=1777,nosuid,nodev tmpfs "$root/tmp"
mount -t tmpfs -o mode=755,nosuid tmpfs "$root/dev"
for name in null zero full random urandom; do
  : >"$root/dev/$name"
  mount --bind "/dev/$name" "$root/dev/$name"
done
mkdir "$root/dev/shm"
mount -t tmpfs -o mode=1777,nosuid,nodev,noexec tmpfs "$root/dev/shm"
test ! -e "$root/dev/net" && test ! -e "$root/dev/dri" && test ! -e "$root/run/user"
chroot "$root" /usr/bin/pacman -U --noconfirm "/gui-smoke/$package"
chroot "$root" /usr/bin/pacman -Qkk meow-paw
[[ $(chroot "$root" /usr/bin/readlink -f /usr/bin/meow-paw) == /usr/lib/meow-paw/meow-paw ]]
chroot "$root" /usr/bin/pacman -Qlq vulkan-swrast | grep -E '^/usr/share/vulkan/icd.d/lvp_icd([.][A-Za-z0-9_-]+)?[.]json$' >"$root/tmp/lvp-files"
mapfile -t icds <"$root/tmp/lvp-files"
[[ ${#icds[@]} -eq 1 ]]
chroot "$root" /usr/bin/install -d -o smoke -g smoke -m 700 /home/smoke/{config,cache,data,state,run}
chroot "$root" /usr/bin/runuser -u smoke -- /usr/bin/env -i \
  PATH=/usr/bin HOME=/home/smoke LANG=C.UTF-8 XDG_CONFIG_HOME=/home/smoke/config \
  XDG_CACHE_HOME=/home/smoke/cache XDG_DATA_HOME=/home/smoke/data \
  XDG_STATE_HOME=/home/smoke/state XDG_RUNTIME_DIR=/home/smoke/run \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/run/no-session-bus \
  DBUS_SYSTEM_BUS_ADDRESS=unix:path=/run/no-system-bus \
  PAW_SMOKE_BUNDLED_CORE="$smoke_core" \
  VK_DRIVER_FILES="${icds[0]}" LIBGL_ALWAYS_SOFTWARE=1 PYTHONDONTWRITEBYTECODE=1 \
  /usr/bin/xvfb-run -a -s '-screen 0 1280x900x24 -nolisten tcp' \
  /usr/bin/python -B /gui-smoke/installed-gui-smoke.py
PRIVATE
