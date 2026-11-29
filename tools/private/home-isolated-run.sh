#!/usr/bin/env bash
# Disposable GitHub-hosted runner only. Elevation is exclusively namespace
# setup; the capture/test command is executed after irreversible drop.
set -euo pipefail
check() {
  local label=$1
  shift
  if ! "$@"; then
    printf 'Paw isolation preflight failed: %s\n' "$label" >&2
    exit 1
  fi
}
if [[ ${1:-} == --hosted-inner ]]; then
  shift
  check post-drop.original-uid-nonroot test "${PAW_CALLER_UID:-0}" != 0
  check post-drop.uid test "$(id -u)" = "$PAW_CALLER_UID"
  check post-drop.gid test "$(id -g)" = "${PAW_CALLER_GID:-}"
  check post-drop.groups test "$(id -G)" = "$PAW_CALLER_GID"
  for kind in net mnt pid; do
    upper=${kind^^}
    key="PAW_OUTSIDE_$upper"
    check "post-drop.$kind-namespace-outside-present" test -n "${!key:-}"
    current=$(readlink "/proc/self/ns/$kind") || check "post-drop.$kind-namespace-read" false
    check "post-drop.$kind-namespace-present" test -n "$current"
    check "post-drop.$kind-namespace" test "$current" != "${!key}"
  done
  for field in CapInh CapPrm CapEff CapBnd CapAmb; do
    check "post-drop.$field" test "$(awk -v key="$field:" '$1==key {print $2}' /proc/self/status)" = 0000000000000000
  done
  check post-drop.no-new-privs test "$(awk '$1=="NoNewPrivs:" {print $2}' /proc/self/status)" = 1
  check post-drop.only-loopback test "$(awk 'NR>2 {gsub(/:/,"",$1); print $1}' /proc/net/dev)" = lo
  check post-drop.run-tmpfs test "$(findmnt --direction backward --first-only --mountpoint /run -nr -o FSTYPE)" = tmpfs
  check post-drop.tmp-tmpfs test "$(findmnt --direction backward --first-only --mountpoint /tmp -nr -o FSTYPE)" = tmpfs
  check post-drop.no-system-bus-socket test ! -S /run/dbus/system_bus_socket
  check post-drop.x11-private-directory test -d /tmp/.X11-unix
  check post-drop.x11-private-empty test -z "$(ls -A /tmp/.X11-unix)"
  check post-drop.session-bus-disabled test "${DBUS_SESSION_BUS_ADDRESS:-}" = unix:path=/nonexistent/paw-no-session-bus
  check post-drop.system-bus-disabled test "${DBUS_SYSTEM_BUS_ADDRESS:-}" = unix:path=/nonexistent/paw-no-system-bus
  printf 'Paw isolation preflight passed: ordinary uid, cleared caps, private net/mount/PID, only loopback\n'
  export PAW_HOSTED_ISOLATION_VERIFIED=1
  exec "$@"
fi
check outer.mode test "${1:-}" = --github-hosted-private-only
check outer.github-actions test "${GITHUB_ACTIONS:-}" = true
check outer.github-hosted-runner test "${RUNNER_ENVIRONMENT:-}" = github-hosted
check outer.ordinary-user test "$(id -u)" != 0
check outer.runner-temp test -d "${RUNNER_TEMP:-}"
shift
self="$(realpath "$0")"
lab=$(mktemp -d "$RUNNER_TEMP/paw-private-XXXXXXXX") || { echo "Paw isolation preflight failed: outer.private-directory" >&2; exit 1; }
for path in home config cache data state runtime; do
  check "outer.private-$path" mkdir -m 700 "$lab/$path"
done
trap 'rmdir "$lab"/{home,config,cache,data,state,runtime} "$lab" 2>/dev/null || :' EXIT
uid="$(id -u)"; gid="$(id -g)"
# Root runs only fixed namespace/mount setup from this literal then execs
# the trusted drop program. Neither repository nor app code runs as root.
sudo --non-interactive -- /usr/bin/env -i PATH=/usr/bin:/bin HOME="$lab/home" LANG=C.UTF-8 \
  XDG_CONFIG_HOME="$lab/config" XDG_CACHE_HOME="$lab/cache" XDG_DATA_HOME="$lab/data" \
  XDG_STATE_HOME="$lab/state" XDG_RUNTIME_DIR="$lab/runtime" \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/paw-no-session-bus \
  DBUS_SYSTEM_BUS_ADDRESS=unix:path=/nonexistent/paw-no-system-bus \
  PAW_OUTSIDE_NET="$(readlink /proc/self/ns/net)" PAW_OUTSIDE_MNT="$(readlink /proc/self/ns/mnt)" \
  PAW_OUTSIDE_PID="$(readlink /proc/self/ns/pid)" PAW_CALLER_UID="$uid" PAW_CALLER_GID="$gid" \
  /usr/bin/unshare --mount --propagation private --net --pid --fork --kill-child --mount-proc \
  /usr/bin/bash -euc '
    check() {
      label=$1
      shift
      if ! "$@"; then printf "Paw isolation preflight failed: %s\n" "$label" >&2; exit 1; fi
    }
    for kind in mnt net pid; do
      upper=${kind^^}
      key=PAW_OUTSIDE_$upper
      current=$(readlink "/proc/self/ns/$kind") || check "bootstrap.$kind-namespace-read" false
      check "bootstrap.$kind-namespace-outside-present" test -n "${!key:-}"
      check "bootstrap.$kind-namespace-present" test -n "$current"
      check "bootstrap.$kind-namespace" test "$current" != "${!key}"
    done
    check bootstrap.private-run-tmpfs /usr/bin/mount -t tmpfs -o mode=0755,nosuid,nodev tmpfs /run
    check bootstrap.private-tmp-tmpfs /usr/bin/mount -t tmpfs -o mode=1777,nosuid,nodev tmpfs /tmp
    check bootstrap.x11-directory /usr/bin/install -d -m 1777 /tmp/.X11-unix
    exec /usr/bin/setpriv --reuid "$PAW_CALLER_UID" --regid "$PAW_CALLER_GID" --clear-groups \
      --no-new-privs --inh-caps=-all --ambient-caps=-all --bounding-set=-all "$@"
  ' namespace-bootstrap /usr/bin/bash "$self" --hosted-inner "$@"
