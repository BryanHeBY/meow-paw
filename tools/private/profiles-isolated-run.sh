#!/usr/bin/env bash
# Disposable GitHub-hosted runner only. Elevation is exclusively namespace
# setup; the capture/test command is executed after irreversible drop.
set -euo pipefail
if [[ ${1:-} == --hosted-inner ]]; then
  shift
  test "$PAW_CALLER_UID" != 0
  test "$(id -u)" = "$PAW_CALLER_UID"
  test "$(id -g)" = "$PAW_CALLER_GID"
  test "$(id -G)" = "$PAW_CALLER_GID"
  for kind in net mnt pid; do
    upper=${kind^^}
    key="PAW_OUTSIDE_$upper"
    test "$(readlink "/proc/self/ns/$kind")" != "${!key}"
  done
  for field in CapInh CapPrm CapEff CapBnd CapAmb; do
    test "$(awk -v key="$field:" '$1==key {print $2}' /proc/self/status)" = 0000000000000000
  done
  test "$(awk '$1=="NoNewPrivs:" {print $2}' /proc/self/status)" = 1
  test "$(awk 'NR>2 {gsub(/:/,"",$1); print $1}' /proc/net/dev)" = lo
  test "$(findmnt -n -o FSTYPE --target /run)" = tmpfs
  test "$(findmnt -n -o FSTYPE --target /tmp)" = tmpfs
  test ! -S /run/dbus/system_bus_socket
  test -d /tmp/.X11-unix
  test -z "$(ls -A /tmp/.X11-unix)"
  test "$DBUS_SESSION_BUS_ADDRESS" = unix:path=/nonexistent/paw-no-session-bus
  test "$DBUS_SYSTEM_BUS_ADDRESS" = unix:path=/nonexistent/paw-no-system-bus
  export PAW_HOSTED_ISOLATION_VERIFIED=1
  exec "$@"
fi
[[ ${1:-} == --github-hosted-private-only && ${GITHUB_ACTIONS:-} == true && ${RUNNER_ENVIRONMENT:-} == github-hosted && $(id -u) != 0 ]]
shift
self="$(realpath "$0")"
lab=$(mktemp -d "$RUNNER_TEMP/paw-private-XXXXXXXX")
for path in home config cache data state runtime; do
  mkdir -m 700 "$lab/$path"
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
    test "$(readlink /proc/self/ns/mnt)" != "$PAW_OUTSIDE_MNT"
    test "$(readlink /proc/self/ns/net)" != "$PAW_OUTSIDE_NET"
    test "$(readlink /proc/self/ns/pid)" != "$PAW_OUTSIDE_PID"
    /usr/bin/mount -t tmpfs -o mode=0755,nosuid,nodev tmpfs /run
    /usr/bin/mount -t tmpfs -o mode=1777,nosuid,nodev tmpfs /tmp
    /usr/bin/install -d -m 1777 /tmp/.X11-unix
    exec /usr/bin/setpriv --reuid "$PAW_CALLER_UID" --regid "$PAW_CALLER_GID" --clear-groups \
      --no-new-privs --inh-caps=-all --ambient-caps=-all --bounding-set=-all "$@"
  ' namespace-bootstrap /usr/bin/bash "$self" --hosted-inner "$@"
