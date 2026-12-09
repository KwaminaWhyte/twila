#!/bin/sh
# Rock Dodge's Play Store screenshots, taken on the Android emulator or
# phone adb sees (the web preview doesn't run games). A finger held on the
# screen steers the ship, so the script holds one with `adb shell input
# swipe` while it waits, and the runs last long enough to look busy.
# Run: sh store/screenshots.sh
. "$(dirname "$0")/../../screenshots-lib.sh"

start_app

# Hold a finger at (x, y) on the screen for `ms` milliseconds.
hold() {
  adb shell input swipe "$1" "$2" "$1" "$2" "$3"
}

# The override line, when the screenshots set one, comes last.
size=$(adb shell wm size | tail -n 1 | sed 's/.*: //' | tr -d '\r')
w=${size%x*}
h=${size#*x}

drive wait "ROCK DODGE"
drive tap "Play"
hold $((w / 3)) $((h * 3 / 4)) 4000 &
held=$!
sleep 3
shot 02-play
# Only the finger: a bare `wait` would also wait for `twila dev`, forever.
wait "$held"

# The run ends on its own; a later-level shot would need a pilot.
drive wait "Game over" 120
shot 04-game-over

drive tap "Menu"
drive wait "ROCK DODGE"
shot 01-menu

drive tap "How to play"
drive wait "Tilt your phone"
shot 05-how-to
