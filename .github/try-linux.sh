#!/usr/bin/env bash
# SPDX-License-Identifier: Zlib
#
# Opens the apps of the folder $1 in two desktops without a screen, Wayland and X11, and leaves
# what they show in the folder $2.
set -uo pipefail

apps=$(realpath "$1")
mkdir -p "$2"
shots=$(realpath "$2")
chmod +x "$apps/hello" "$apps/notes"
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$(mktemp -d)}
failed=0

[ "$("$apps/hello")" = "Hello from hello" ] || { echo "hello: wrong"; failed=1; }

# An app that is still open after some seconds has started well: 124 is the code of `timeout`.
open_many() {
    local good=0 code
    for _ in 1 2 3 4 5; do
        timeout 3 "$apps/notes" > "$shots/$1.log" 2>&1
        code=$?
        if [ $code = 124 ]; then good=$((good + 1)); else echo "$1: code $code"; cat "$shots/$1.log"; fi
    done
    echo "$1: $good of 5"
    [ $good = 5 ] || failed=1
}

# Version 9 only knows the long name.
case "$(weston --version)" in *" 9."*) backend=headless-backend.so ;; *) backend=headless ;; esac
weston --backend=$backend --socket=dryn --idle-time=0 --width=1024 --height=768 > "$shots/weston.log" 2>&1 &
weston=$!
sleep 2
WAYLAND_DISPLAY=dryn open_many wayland
kill -0 $weston || { echo "weston closed"; failed=1; }
kill $weston

unset WAYLAND_DISPLAY
Xvfb :7 -screen 0 1024x768x24 > "$shots/xvfb.log" 2>&1 &
sleep 2
export DISPLAY=:7
open_many x11
"$apps/notes" > /dev/null 2>&1 &
sleep 3
import -window root "$shots/x11.png"
colors=$(identify -format %k "$shots/x11.png")
echo "x11: $colors colors"
[ "$colors" -gt 20 ] || failed=1
kill %3 %2 2> /dev/null
exit $failed
