#!/bin/bash
# Memory of a Twila app on an Android phone, state by state, with what holds
# it: bench/results/2026-12-11-galaxy-scg25-game-memory.md.
#
#   bench/game_memory.sh snap  <package> <out> <label>
#   bench/game_memory.sh dodge <apk> <out> [play seconds]
#
# snap: `dumpsys meminfo` and `dumpsys gfxinfo` of the app now, to
#   <out>/meminfo-<label>.txt and gfxinfo-<label>.txt, and one line in
#   <out>/states.txt: total PSS, EGL mtrack (window and canvas buffers the
#   GPU has drawn into), GL mtrack (GPU memory: wgpu's, and the UI
#   toolkit's caches), native heap, the gralloc buffers allocated, and what
#   the UI toolkit's (HWUI's) GPU cache holds.
# dodge: installs examples/dodge.twl's APK fresh and snaps the menu, the
#   store pushed over it (6 s, and 14 s: after the idle GPU device goes),
#   the menu again, then plays with bench/game_session.py (PSS every 5 s,
#   frames, CPU) and snaps the end and the menu after it. The taps are for
#   a 1080 x 2340 screen.
#
# ANDROID_SERIAL picks the phone.
set -u
cd "$(dirname "$0")/.."
S=${ANDROID_SERIAL:-$(adb devices | awk 'NR > 1 && $2 == "device" {print $1; exit}')}
export ANDROID_SERIAL=$S
A="adb -s $S"
mb() { echo "${1:-0}" | awk '{printf "%.1f", $1/1024}'; } # KB to MB

snap() { # package out label
  local p=$1 out=$2 label=$3 m g
  mkdir -p "$out"
  m="$out/meminfo-$label.txt"; g="$out/gfxinfo-$label.txt"
  $A shell dumpsys meminfo "$p" > "$m"
  $A shell dumpsys gfxinfo "$p" > "$g"
  printf "%-18s PSS %6s  EGL %5s  GL %5s  native %5s  buffers %s  hwui %s\n" "$label" \
    "$(mb "$(awk '/TOTAL PSS/ {print $3}' "$m")")" \
    "$(mb "$(awk '/EGL mtrack/ {print $3}' "$m")")" \
    "$(mb "$(awk '/ GL mtrack/ {print $3}' "$m")")" \
    "$(mb "$(awk '/Native Heap:/ {print $3}' "$m")")" \
    "$(grep -c 'KiB |' "$g")" \
    "$(grep -A1 'Total GPU memory usage' "$g" | tail -1 | sed 's/.*bytes, //')" | tee -a "$out/states.txt"
}

case $1 in
  snap) snap "$2" "$3" "$4" ;;
  dodge)
    apk=$2; out=$3; secs=${4:-60}; p=dev.twila.app.dodge
    mkdir -p "$out"; rm -f "$out/states.txt"
    $A install -r "$apk" > /dev/null
    $A shell pm clear $p > /dev/null
    $A shell input keyevent KEYCODE_WAKEUP
    $A shell logcat -c
    $A shell am start -W -n $p/.MainActivity > /dev/null
    sleep 8; snap $p "$out" menu
    $A shell input tap 540 1684; sleep 6; snap $p "$out" store   # Store
    sleep 8; snap $p "$out" store-14s
    $A shell input keyevent KEYCODE_BACK; sleep 6; snap $p "$out" menu-after-store
    $A shell input tap 540 1487; sleep 1                          # Play
    python3 bench/game_session.py $p "$secs" "$out" --again 540,700 --again 540,820 > "$out/summary.txt"
    tail -7 "$out/summary.txt"
    snap $p "$out" after-session
    $A shell input keyevent KEYCODE_BACK; sleep 6; snap $p "$out" menu-after-play
    $A shell logcat -d -s 'Twila:*' > "$out/logcat.txt"
    ;;
esac
