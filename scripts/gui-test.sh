#!/bin/sh
# Run the GTK test suite on a throwaway virtual display, so the windows the
# scenarios present never flash over the desktop someone is working on.
# Extra arguments go to cargo: `./scripts/gui-test.sh --lib gtk_widget_scenarios`.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
dpy=:5

command -v gtk4-broadwayd >/dev/null ||
    { echo "gtk4-broadwayd is missing: install gtk4" >&2; exit 1; }
log=$(mktemp)
# A daemon already on that display makes this one exit at once, and then the
# run simply uses the older one; only the pid we got is ours to stop.
gtk4-broadwayd "$dpy" >/dev/null 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null; rm -f "$log"' EXIT
sleep 1

cd "$here"
# Output is kept aside and printed after the run: a suite that quietly
# skipped for lack of a display would otherwise report the gate green
# without having tested a single widget.
if ! GDK_BACKEND=broadway BROADWAY_DISPLAY=$dpy \
        nice -n 19 env -u RUSTC_WRAPPER cargo test -j 8 --features gui "$@" \
        >"$log" 2>&1; then
    cat "$log"
    exit 1
fi
cat "$log"
if grep -q 'gui: SKIP' "$log"; then
    echo "ERROR: GTK could not start on $dpy, the GUI suite was skipped" >&2
    exit 1
fi
