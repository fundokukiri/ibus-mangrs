#!/bin/sh
# Run the engine with a minimal /dev that has no uinput node: the sim must never
# be able to press a real key on this desktop.
exec bwrap --bind / / --dev /dev --die-with-parent "$@"
