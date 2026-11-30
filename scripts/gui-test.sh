#!/bin/sh
# Run the GTK test suite on a throwaway virtual display, so the windows the
# scenarios present never flash over the desktop someone is working on.
# Extra arguments go to cargo: `./scripts/gui-test.sh --lib gtk_widget_scenarios`.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)

command -v gtk4-broadwayd >/dev/null ||
    { echo "gtk4-broadwayd is missing: install gtk4" >&2; exit 1; }

# Take the first display number whose daemon survives: one started on a taken
# display exits at once, and the run would then have no display at all.
dpy=""
for n in 5 6 7 8 9; do
    gtk4-broadwayd ":$n" >/dev/null 2>&1 &
    pid=$!
    sleep 1
    if kill -0 "$pid" 2>/dev/null; then
        dpy=":$n"
        break
    fi
done
[ -n "$dpy" ] || { echo "no free broadway display in :5-:9" >&2; exit 1; }
trap 'kill "$pid" 2>/dev/null' EXIT

cd "$here"
GDK_BACKEND=broadway BROADWAY_DISPLAY=$dpy \
    nice -n 19 env -u RUSTC_WRAPPER cargo test -j 8 --features gui "$@"
