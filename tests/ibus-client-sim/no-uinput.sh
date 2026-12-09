#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Fundoku
# Run the engine with no `/dev/uinput`, so a test can never press a real key on
# the desktop.
#
#   no /dev/uinput  -- nothing to hide behind, run as is
#   bwrap           -- a minimal /dev inside a private namespace (unprivileged)
#
# With `/dev/uinput` reachable and no way to hide it the engine would inject
# real Backspaces into whatever window has focus — and the client here cannot
# see them, so the text would come out wrong too. Refuse instead.
#
# `unshare -rm` was tried and dropped: inside a user namespace the engine's
# D-Bus connection gets no reply (`org.freedesktop.DBus.Error.NoReply`), so the
# engine never registers and there is nothing to test.
if [ ! -e /dev/uinput ]; then
    exec "$@"
fi
if command -v bwrap >/dev/null 2>&1; then
    exec bwrap --bind / / --dev /dev --die-with-parent "$@"
fi
echo "cannot hide /dev/uinput from the engine: install bubblewrap (bwrap)," >&2
echo "or run on a machine without /dev/uinput" >&2
exit 4
