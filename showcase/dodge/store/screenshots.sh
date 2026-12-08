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

size=$(adb shell wm size | sed 's/.*: //' | tr -d '\r')
w=${size%x*}
h=${size#*x}

drive wait "ROCK DODGE"
drive tap "Play"
hold $((w / 3)) $((h * 3 / 4)) 4000 &
sleep 3
shot 02-play
wait

# Weave left and right for a while, for a later level.
for _ in 1 2 3 4 5 6; do
  hold $((w / 4)) $((h * 3 / 4)) 2500
  hold $((w * 3 / 4)) $((h * 3 / 4)) 2500
done
shot 03-play-later

drive wait "Game over" 120
shot 04-game-over

drive tap "Menu"
drive wait "ROCK DODGE"
shot 01-menu

drive tap "How to play"
drive wait "Tilt your phone"
shot 05-how-to
