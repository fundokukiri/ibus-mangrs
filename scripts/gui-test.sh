#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Fundoku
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

# Plain cargo, every core: the suite is a superset of plain `cargo test` (it
# adds the 99 gui tests) and takes the same 43 s at 1, 8 or 16 threads. Nothing
# here needs a job cap — see the machine gotchas in AGENTS.md, which also hold
# the capped `-j 2` / `taskset` fallback for the day the machine lags again.
cd "$here"
GDK_BACKEND=broadway BROADWAY_DISPLAY=$dpy \
    nice -n 19 env -u RUSTC_WRAPPER cargo test --features gui "$@"
