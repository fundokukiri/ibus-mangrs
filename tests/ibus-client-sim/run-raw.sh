#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Fundoku
# Run the headless client against a private ibus-daemon: nothing touches the
# owner's session bus, config or keyboard. Usage:
#   ./run.sh --text "hieenj " --speed 60 --lag 30
#   MANGRS_SIM_MODE=preedit MANGRS_SIM_ATOMIC=1 ./run.sh --text "hieenj "
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# The binary is committed next to this script (target/ is ignored), so a clone
# can run the tool without a Rust toolchain; a fresh build replaces it.
bin="${MANGRS_SIM_BIN:-$here/ibus-client-sim}"
if [ ! -x "$bin" ]; then
    echo "no ibus-client-sim binary, building it..." >&2
    (cd "$here" && cargo build --release) || exit 2
    cp "$here/target/release/ibus-client-sim" "$bin" && strip "$bin" 2>/dev/null
fi
[ -x "$bin" ] || { echo "cannot build ibus-client-sim" >&2; exit 2; }
# The engine to test: an explicit path, then the build this checkout produces,
# then the installed one, then whatever is on PATH.
engine="${MANGRS_SIM_ENGINE:-}"
if [ -z "$engine" ]; then
    for c in "$here/../../target/release/ibus-engine-mangrs" \
             "$here/../../target/debug/ibus-engine-mangrs" \
             /usr/lib/ibus-mangrs/ibus-engine-mangrs \
             "$(command -v ibus-engine-mangrs 2>/dev/null)"; do
        [ -n "$c" ] && [ -x "$c" ] && { engine="$c"; break; }
    done
fi
[ -n "$engine" ] && [ -x "$engine" ] || {
    echo "no engine binary: build it (cargo build --release) or install it," >&2
    echo "or pass MANGRS_SIM_ENGINE=/path/to/ibus-engine-mangrs" >&2
    exit 2
}
command -v dbus-run-session >/dev/null 2>&1 || {
    echo "dbus-run-session not found: install dbus (it ships with it)" >&2
    exit 2
}

# A switch is a TOML boolean: accept the 0/1 form the READMEs also show.
bool() { case "$1" in 1|true|yes|on) echo true ;; *) echo false ;; esac; }

tmp=$(mktemp -d)
if [ -n "${MANGRS_SIM_KEEP:-}" ]; then
    echo "kept: $tmp" >&2
    trap - EXIT
else
    trap 'rm -rf "$tmp"' EXIT
fi
mkdir -p "$tmp/config/ibus-mangrs" "$tmp/cache"
cat >"$tmp/config/ibus-mangrs/config.toml" <<EOF
mode = "${MANGRS_SIM_MODE:-flow}"
experimental_features = $(bool "${MANGRS_SIM_EXP:-false}")
keep_repeats_raw = $(bool "${MANGRS_SIM_RAW:-false}")
flow_atomic_rewrite = $(bool "${MANGRS_SIM_ATOMIC:-false}")
auto_correct = true
auto_restore = true
debug_log = $(bool "${MANGRS_SIM_LOG:-false}")
debug_log_keys = $(bool "${MANGRS_SIM_LOG:-false}")
debug_log_text = $(bool "${MANGRS_SIM_LOG:-false}")
EOF

# No WAYLAND_DISPLAY and no DISPLAY inside: the engine then has no key
# injection, so it can never press a real key on the owner's desktop.
exec dbus-run-session -- sh -c '
  cfg="$1"
  export XDG_CONFIG_HOME="$cfg"
  export XDG_CACHE_HOME="$cfg/cache"
  engine="$2"
  wrap="$3"
  shift 3
  # The engine must never reach the real keyboard device: the tests would
  # otherwise press Backspace into whatever window the owner has focused.
  env -u WAYLAND_DISPLAY -u DISPLAY IBUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" \
    "$wrap" "$engine" >"$cfg/engine.log" 2>&1 &
  pid=$!
  i=0
  while [ $i -lt 40 ]; do
    dbus-send --session --print-reply --dest=org.freedesktop.DBus / \
      org.freedesktop.DBus.GetNameOwner string:org.freedesktop.IBus.mangrs >/dev/null 2>&1 && break
    i=$((i + 1))
    sleep 0.25
  done
  if ! dbus-send --session --print-reply --dest=org.freedesktop.DBus / \
      org.freedesktop.DBus.GetNameOwner string:org.freedesktop.IBus.mangrs >/dev/null 2>&1; then
    echo "engine did not register; its output:" >&2
    cat "$cfg/engine.log" >&2
    kill "$pid" 2>/dev/null
    exit 3
  fi
  [ -n "${MANGRS_SIM_MONITOR:-}" ] && { dbus-monitor --session >"$cfg/monitor.txt" 2>&1 & }
  env -u WAYLAND_DISPLAY -u DISPLAY "$@"
  status=$?
  kill "$pid" 2>/dev/null
  wait "$pid" 2>/dev/null
  exit $status
' sh "$tmp/config" "$engine" "$here/no-uinput.sh" "$bin" "$@"
