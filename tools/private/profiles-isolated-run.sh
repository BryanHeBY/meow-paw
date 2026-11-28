#!/usr/bin/env bash
# Fresh per-invocation sandbox. Never elevate or use a fallback to host state.
set -euo pipefail
if [[ ${1:-} == --inner ]]; then
  shift
  for kind in net user mnt; do
    upper=${kind^^}
    key="PAW_OUTSIDE_$upper"
    [[ $(readlink "/proc/self/ns/$kind") != "${!key}" ]]
  done
  [[ $(xargs </proc/self/uid_map) == "0 $PAW_CALLER_UID 1" ]]
  [[ $(xargs </proc/self/gid_map) == "0 $PAW_CALLER_GID 1" ]]
  [[ $(awk 'NR>2 {gsub(/:/,"",$1); print $1}' /proc/net/dev) == lo ]]
  exec "$@"
fi
[[ ${1:-} == --private-only && $(id -u) != 0 ]]
shift
lab=$(mktemp -d "${RUNNER_TEMP:-/tmp}/paw-private-XXXXXXXX")
trap 'rmdir "$lab" 2>/dev/null || :' EXIT
for path in home config cache data state runtime; do
  mkdir -m 700 "$lab/$path"
done
# Only remove these named empty dirs, without a recursive or unchecked cleanup.
trap 'rmdir "$lab"/{home,config,cache,data,state,runtime} "$lab" 2>/dev/null || :' EXIT
env -i PATH="$PATH" HOME="$lab/home" LANG=C.UTF-8 XDG_CONFIG_HOME="$lab/config" \
  XDG_CACHE_HOME="$lab/cache" XDG_DATA_HOME="$lab/data" XDG_STATE_HOME="$lab/state" \
  XDG_RUNTIME_DIR="$lab/runtime" DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/paw-no-session-bus \
  DBUS_SYSTEM_BUS_ADDRESS=unix:path=/nonexistent/paw-no-system-bus \
  PAW_OUTSIDE_NET="$(readlink /proc/self/ns/net)" PAW_OUTSIDE_USER="$(readlink /proc/self/ns/user)" \
  PAW_OUTSIDE_MNT="$(readlink /proc/self/ns/mnt)" PAW_CALLER_UID="$(id -u)" PAW_CALLER_GID="$(id -g)" \
  unshare --user --map-root-user --net --mount bash "$0" --inner "$@"
