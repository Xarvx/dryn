#!/usr/bin/env bash
# SPDX-License-Identifier: Zlib
#
# Tries the exported apps of the folder $1: opens them in two desktops without a screen, Wayland
# and X11, and reads their images as the tools of Linux do. Leaves what they show in the folder $2.
set -uo pipefail

apps=$(realpath "$1")
mkdir -p "$2"
shots=$(realpath "$2")
work=$(mktemp -d)
hello="$apps/hello.AppImage"
notes="$apps/Bloc de notas.AppImage"
chmod +x "$hello" "$notes"
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$(mktemp -d)}
failed=0

# Compares what a check gives ($2) with what is expected ($3).
is() {
    if [ "$2" = "$3" ]; then echo "$1: ok"; else echo "$1: wrong: $2"; failed=1; fi
}

is "console program" "$("$hello")" "Hello from hello"

# The image starts where the program ends: after its list of sections.
program_end() {
    python3 -c 'import struct, sys
head = open(sys.argv[1], "rb").read(64)
assert head[8:11] == b"AI\x02"
start, size, count = struct.unpack_from("<Q", head, 40) + struct.unpack_from("<HH", head, 58)
print(start + size * count)' "$1"
}

unsquashfs -strict-errors -no-progress -o "$(program_end "$notes")" -d "$work/image" "$notes" > "$work/log" 2>&1 \
    || { cat "$work/log"; failed=1; }
id=com.example.notes
is "files" "$(cd "$work/image" && ls -A | LC_ALL=C sort | tr '\n' ' ')" ".DirIcon AppRun $id.desktop $id.png "
is "icon" "$(identify -format '%m %w %h' "png:$work/image/.DirIcon")" "PNG 256 256"
is "app data" "$(desktop-file-validate "$work/image/$id.desktop" 2>&1)" ""
is "opened from its image" "$(unsquashfs -no-progress -o "$(program_end "$hello")" -d "$work/hello" "$hello" > /dev/null \
    && APPIMAGE="$hello" "$work/hello/AppRun")" "Hello from hello"
# Its name depends on the system.
seven=$(command -v 7zz || command -v 7z)
tail -c "+$(($(program_end "$notes") + 1))" "$notes" > "$work/image.sqfs"
is "7-Zip" "$("$seven" e -so "$work/image.sqfs" "$id.desktop" 2> /dev/null | head -1)" "[Desktop Entry]"
# It does not look so far into a file. Gear Lever then uses `unsquashfs`, but only if 7-Zip has not
# taken a part of the program for something else.
is "7-Zip with the program" "$("$seven" t "$notes" > /dev/null 2>&1; echo $?)" "2"
# The system opens the image too.
mkdir "$work/mounted"
sudo mount -o loop,ro,offset="$(program_end "$notes")" "$notes" "$work/mounted"
is "mounted" "$(diff -r "$work/image" "$work/mounted" && echo same)" "same"
sudo umount "$work/mounted"
# AppImageLauncher runs a copy in memory of the program alone.
is "copy in memory" "$(python3 -c 'import os, sys
program = bytearray(open(sys.argv[1], "rb").read(int(sys.argv[2])))
program[8:11] = bytes(3)
copy = os.memfd_create("app")
os.write(copy, program)
os.execv(f"/proc/self/fd/{copy}", ["app"])' "$hello" "$(program_end "$hello")")" "Hello from hello"
is "option of a tool" "$("$notes" --appimage-extract 2> /dev/null; echo $?)" "127"

# An app that is still open after some seconds has started well: 124 is the code of `timeout`.
open_many() {
    local good=0 code
    for _ in 1 2 3 4 5; do
        timeout 3 "$notes" > "$shots/$1.log" 2>&1
        code=$?
        if [ $code = 124 ]; then good=$((good + 1)); else echo "$1: code $code"; cat "$shots/$1.log"; fi
    done
    is "$1" "$good of 5" "5 of 5"
}

# Version 9 only knows the long name.
case "$(weston --version)" in *" 9."*) backend=headless-backend.so ;; *) backend=headless ;; esac
weston --backend=$backend --socket=dryn --idle-time=0 --width=1024 --height=768 > "$shots/weston.log" 2>&1 &
weston=$!
sleep 2
WAYLAND_DISPLAY=dryn open_many wayland
is "id in Wayland" "$(WAYLAND_DEBUG=1 WAYLAND_DISPLAY=dryn timeout 2 "$notes" 2>&1 | grep -o 'set_app_id(.*')" "set_app_id(\"$id\")"
kill -0 $weston || { echo "weston closed"; failed=1; }
kill $weston

unset WAYLAND_DISPLAY
Xvfb :7 -screen 0 1024x768x24 > "$shots/xvfb.log" 2>&1 &
screen=$!
sleep 2
export DISPLAY=:7
open_many x11
"$notes" > /dev/null 2>&1 &
app=$!
sleep 3
is "id in X11" "$(xprop -name "Bloc de notas" WM_CLASS)" "WM_CLASS(STRING) = \"$id\", \"$id\""
import -window root "$shots/x11.png"
colors=$(identify -format %k "$shots/x11.png")
is "x11 shows the app" "$([ "$colors" -gt 20 ] && echo yes || echo "$colors colors")" "yes"
kill $app $screen 2> /dev/null
rm -rf "$work"
exit $failed
