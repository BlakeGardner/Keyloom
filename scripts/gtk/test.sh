#!/bin/sh
# Run the tests of the GTK interface on a display that draws to no
# screen: weston's headless backend, started here and stopped again.
# The tests refuse to run on any other display, so they can never open
# a window on the desktop of whoever runs them.
#
# It needs the GTK and libadwaita headers and weston:
# scripts/gtk/in-container.sh scripts/gtk/test.sh runs it where they
# are. Arguments go to `cargo test`, after `--`: a test's name, say.
set -eu

if [ -z "${XDG_RUNTIME_DIR:-}" ]; then
    echo "XDG_RUNTIME_DIR is not set: there is nowhere for a display's socket" >&2
    exit 1
fi

display=keyloom-gtk-test-$$
weston --backend=headless --width=1600 --height=1000 --socket="$display" \
    >/dev/null 2>&1 &
weston=$!
trap 'kill "$weston" 2>/dev/null || true' EXIT

# The compositor is ready once its socket exists.
tries=0
while [ ! -S "$XDG_RUNTIME_DIR/$display" ]; do
    tries=$((tries + 1))
    if [ "$tries" -gt 250 ]; then
        echo "weston did not start" >&2
        exit 1
    fi
    sleep 0.02
done

# This display and no other; the software renderer, so a picture is
# the same on a workstation and on a CI runner.
unset DISPLAY
export WAYLAND_DISPLAY="$display"
export GDK_BACKEND=wayland
export GSK_RENDERER=cairo
export KEYLOOM_GTK_TEST_DISPLAY="$display"

cargo test --locked --no-default-features --features gtk -- "$@"
