#!/usr/bin/env bash
# Shared bootstrap for the two disposable GitHub-hosted AArch64 jobs.
# Callers allocate work/root below RUNNER_TEMP and run with set -euo pipefail.

archrun() { sudo chroot "$root" "$@"; }

# These mounts only exist in a disposable CI runner. Tear them down even on failure.
cleanup_mounts() {
  sudo umount "$root/proc" 2>/dev/null || true
  sudo umount -R "$root/dev" 2>/dev/null || true
  sudo umount "$root" 2>/dev/null || true
}

bootstrap_arch_arm_root() {
  fingerprint=68B3537F39A313B3E574D06777193F152BDBE6A6
  mirror=https://ca.us.mirror.archlinuxarm.org
  image=ArchLinuxARM-aarch64-latest.tar.gz
  download() {
    curl --fail --show-error --silent --location --retry 3 \
      --proto '=https' --proto-redir '=https' --output "$2" "$1"
  }
  download "$mirror/os/$image" "$work/$image"
  download "$mirror/os/$image.sig" "$work/$image.sig"
  download "https://keyserver.ubuntu.com/pks/lookup?op=get&search=0x$fingerprint" "$work/key.asc"
  gpg --homedir "$work/gnupg" --batch --import "$work/key.asc"
  gpg --homedir "$work/gnupg" --batch --export "$fingerprint" >"$work/rootfs-keyring.gpg"
  test -s "$work/rootfs-keyring.gpg"
  gpgv --keyring "$work/rootfs-keyring.gpg" "$work/$image.sig" "$work/$image"
  image_sha=$(sha256sum "$work/$image" | cut -d' ' -f1)
  sudo tar --numeric-owner --acls --xattrs --xattrs-include="*" -xzf "$work/$image" -C "$root"
  rm "$work/$image"

  sudo rm -f "$root/etc/resolv.conf"
  sudo install -m644 /etc/resolv.conf "$root/etc/resolv.conf"
  printf 'Server = %s/$arch/$repo\n' "$mirror" | sudo tee "$root/etc/pacman.d/mirrorlist" >/dev/null
  trap cleanup_mounts EXIT
  # A bare chroot path is not a mount point. Pacman's CheckSpace uses the
  # chroot's mount table, so bind the root to itself as arch-chroot does.
  sudo mount --bind "$root" "$root"
  sudo mount --rbind /dev "$root/dev"
  sudo mount --make-rslave "$root/dev"
  sudo mount -t proc proc "$root/proc"

  archrun findmnt --target /var/cache/pacman/pkg
  archrun df -h /var/cache/pacman/pkg
  archrun pacman-key --init
  archrun pacman-key --populate archlinuxarm
}
