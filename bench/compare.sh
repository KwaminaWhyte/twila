#!/bin/bash
# The benchmark comparison: Twila, React Native, Flutter and (Android only)
# Compose Multiplatform, Nitro UI and Exact, the same three
# apps each (counter, list10k, chat), measured the same way on an Android
# device and an iOS simulator or iPhone. Method: bench/results/scorecard.md.
#
#   bench/compare.sh [build] [android] [ios]   (default: all three)
#
# Settings (environment):
#   ANDROID_SERIAL   the Android device (`adb devices`); a real phone is best
#   IOS_DEVICE       a simulator UDID (default: the booted one), or a
#                    physical iPhone's identifier (`xcrun devicectl list devices`)
#   TWILA_TEAM       Apple team for Twila's iPhone build (sizes; real iPhones)
#   RUNS=10          cold launches per app
#   ROUNDS=1         rounds of everything; the tables take the median
#   FIRST_ROUND=1    number of the first round (to add rounds to a day's runs)
#   FRAMEWORKS="twila react-native flutter kmp nitro-ui exact"   APPS="counter list10k chat"
#   OUT_ANDROID, OUT_IOS  where raw output goes (default
#                    bench/results/raw/<date>-<platform>-<device>/round-<n>)
#
# Needs: adb, Xcode, Node (React Native), Flutter, cargo-ndk, python3.
# Every number it prints is also in <out>/results.csv, and every command's
# raw output is in <out>.
set -u
cd "$(dirname "$0")/.."
ROOT=$PWD
C=$ROOT/bench/competitors
RUNS=${RUNS:-10}
ROUNDS=${ROUNDS:-1}
FRAMEWORKS=${FRAMEWORKS:-"twila react-native flutter kmp nitro-ui exact"}
APPS=${APPS:-"counter list10k chat"}
TWILA=${TWILA:-$ROOT/target/release/twila}
STEPS=${*:-"build android ios"}
DATE=$(date +%Y-%m-%d)

say() { printf '%s\n' "$*" >&2; }
has() { case " $STEPS " in *" $1 "*) return 0;; esac; return 1; }

# --------------------------------------------------------------- the apps

# The Twila source for each app.
twl() { case $1 in counter) echo examples/counter.twl;; *) echo bench/$1.twl;; esac; }
# React Native app names (app.json `name`, the Xcode scheme).
rn_name() { case $1 in counter) echo Counter;; list10k) echo BigList;; chat) echo Chat;; esac; }

package() { # framework app -> Android package / iOS bundle id
  case $1 in
    twila) echo dev.twila.app.$2;;
    react-native) echo dev.twila.bench.rn.$2;;
    flutter) echo dev.twila.bench.flutter.bench_$2;;
    kmp) echo dev.twila.bench.kmp.$2;;
    nitro-ui) echo dev.twila.bench.nitro.$2;;
    exact) echo dev.twila.bench.exact.$2;;
  esac
}

activity() { case $1 in exact) echo exact.android.ExactActivity;; *) echo .MainActivity;; esac; }

apk() {
  case $1 in
    twila) ls "$ROOT"/build/android/$2/app/build/outputs/apk/release/*arm64-v8a*.apk 2>/dev/null | head -1;;
    react-native) echo "$C/react-native/$2/android/app/build/outputs/apk/release/app-release.apk";;
    flutter) echo "$C/flutter/$2/build/app/outputs/flutter-apk/app-arm64-v8a-release.apk";;
    kmp) echo "$C/kmp/app/build/outputs/apk/$2/release/app-$2-release.apk";;
    nitro-ui) echo "$C/nitro-ui/build/$2.apk";;
    exact) echo "$C/exact/$2/.exact/build/android/app.apk";;
  esac
}

sim_app() { # a release build for the simulator ("" if there's none)
  case $1 in
    twila) echo "$ROOT/build/ios/$2/dd/Build/Products/Release-iphonesimulator/App.app";;
    react-native) echo "$C/react-native/$2/ios/build/sim/Build/Products/Release-iphonesimulator/$(rn_name $2).app";;
    flutter) echo "";; # Flutter has no release mode on the simulator
    *) echo "";; # Android only so far
  esac
}

device_app() { # a release build for iPhones (arm64)
  case $1 in
    twila) echo "$ROOT/build/ios/$2/App.xcarchive/Products/Applications/App.app";;
    react-native) echo "$C/react-native/$2/ios/build/device/Build/Products/Release-iphoneos/$(rn_name $2).app";;
    flutter) echo "$C/flutter/$2/build/ios/iphoneos/Runner.app";;
  esac
}

# ------------------------------------------------------------------ build

build() {
  local f=$1 a=$2
  say "== build $f $a"
  case $f in
    twila)
      "$TWILA" build android "$(twl $a)" || return 1
      TWILA_NO_INSTALL=1 "$TWILA" build ios --simulator "$(twl $a)" || return 1
      if [ -n "${TWILA_TEAM:-}" ]; then
        "$TWILA" build ios "$(twl $a)" || return 1
      else
        say "   (no TWILA_TEAM: skipping Twila's iPhone build, so no iPhone size)"
      fi;;
    react-native)
      (cd "$C/react-native/$a" && npm ci --silent && CI=1 npx expo prebuild --clean --no-install) || return 1
      (cd "$C/react-native/$a/android" && ./gradlew -q assembleRelease -PreactNativeArchitectures=arm64-v8a) || return 1
      (cd "$C/react-native/$a/ios" && pod install --silent &&
        xcodebuild -workspace "$(rn_name $a).xcworkspace" -scheme "$(rn_name $a)" -configuration Release \
          -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' -derivedDataPath build/sim build -quiet &&
        xcodebuild -workspace "$(rn_name $a).xcworkspace" -scheme "$(rn_name $a)" -configuration Release \
          -sdk iphoneos -destination 'generic/platform=iOS' -derivedDataPath build/device CODE_SIGNING_ALLOWED=NO build -quiet) || return 1;;
    flutter)
      (cd "$C/flutter/$a" && flutter build apk --release --split-per-abi --target-platform android-arm64 &&
        flutter build ios --release --no-codesign) || return 1;;
    nitro-ui) "$C/nitro-ui/build.sh" "$a" || return 1;;
    exact) # `exact` from github.com/expo/exact, and KOTLINC set
      (cd "$C/exact/$a" && exact build android --profile app-drop) || return 1;;
    kmp)
      (cd "$C/kmp" && ./gradlew -q "assemble$(echo "$a" | python3 -c 'print(input().capitalize())')Release") || return 1;;
  esac
}

# ---------------------------------------------------------------- results

CSV=""
record() { # platform framework app metric value unit
  printf '%s,%s,%s,%s,%s,%s\n' "$@" >> "$CSV"
  printf '  %-8s %-13s %-8s %-28s %s %s\n' "$@" >&2
}

stats() { # numbers on stdin -> "median min max n"
  python3 -c '
import sys, statistics as s
v = sorted(float(x) for x in sys.stdin.read().split())
print("%.1f %.1f %.1f %d" % (s.median(v), v[0], v[-1], len(v)) if v else "nan nan nan 0")'
}

bytes_of() { # total size of a file or folder, in bytes
  python3 -c '
import os, sys
p = sys.argv[1]
if os.path.isfile(p): print(os.path.getsize(p))
else: print(sum(os.path.getsize(os.path.join(d, f)) for d, _, fs in os.walk(p) for f in fs if not os.path.islink(os.path.join(d, f))))' "$1"
}

mb() { python3 -c "print('%.2f' % ($1 / 1048576))"; }

# ---------------------------------------------------------------- Android

# "+1s675ms" / "+908ms" -> 1675
launch_ms() { python3 -c '
import re, sys
m = re.search(r"\+(?:(\d+)s)?(\d+)ms", sys.argv[1])
print(int(m.group(1) or 0) * 1000 + int(m.group(2)) if m else "")' "$1"; }

android() {
  local serial
  serial=${ANDROID_SERIAL:-$(adb devices | awk 'NR > 1 && $2 == "device" {print $1; exit}')}
  [ -n "$serial" ] || { say "no Android device: skipping Android"; return; }
  export ANDROID_SERIAL=$serial
  local model sdk real
  model=$(adb shell getprop ro.product.model | tr -d '\r')
  sdk=$(adb shell getprop ro.build.version.release | tr -d '\r')
  case $serial in emulator-*) real=emulator;; *) real=phone;; esac
  OUT=${OUT_ANDROID:-$ROOT/bench/results/raw/$DATE-android-$(echo "$model" | tr ' A-Z' '-a-z')}/round-$ROUND
  mkdir -p "$OUT"; CSV=$OUT/results.csv
  [ -f "$CSV" ] || echo "platform,framework,app,metric,value,unit" > "$CSV"
  {
    echo "serial: $serial ($real)"; echo "model: $model"; echo "android: $sdk"
    adb shell getprop ro.product.cpu.abi | tr -d '\r'
    adb shell wm size; adb shell cat /proc/meminfo | head -1
  } > "$OUT/device.txt"
  say "== Android: $model, Android $sdk ($serial, $real) -> $OUT"
  read -r W H < <(adb shell wm size | tail -1 | sed 's/.*: //; s/x/ /')

  for f in $FRAMEWORKS; do for a in $APPS; do
    local p apkf raw
    p=$(package $f $a); apkf=$(apk $f $a); raw=$OUT/$f-$a
    [ -f "$apkf" ] || { say "no APK for $f $a ($apkf): run the build step"; continue; }
    say "-- $f $a"
    record android $f $a apk_arm64_mb "$(mb "$(bytes_of "$apkf")")" MiB
    adb install -r "$apkf" > /dev/null || { say "install failed"; continue; }

    # Cold start: force stop, launch, wait for content. `am start -W`'s
    # TotalTime is the first frame; `Fully drawn` is the first frame with
    # content (every app reports it the same way: reportFullyDrawn).
    : > "$raw-launch.txt"
    adb shell am force-stop $p; adb shell am start -W -n $p/$(activity $f) > /dev/null; sleep 3 # warm-up
    for i in $(seq 1 "$RUNS"); do
      adb shell am force-stop $p; sleep 1; adb logcat -c
      local am drawn
      am=$(adb shell am start -W -n $p/$(activity $f) | tr -d '\r')
      drawn=""
      for _ in $(seq 1 50); do
        drawn=$(adb logcat -d -s ActivityTaskManager:I | grep "Fully drawn $p" | tail -1)
        [ -n "$drawn" ] && break; sleep 0.2
      done
      { echo "run $i"; echo "$am"; echo "$drawn"; } >> "$raw-launch.txt"
      echo "$am" | sed -n 's/^TotalTime: //p' >> "$raw-first-frame.txt.tmp"
      launch_ms "$drawn" >> "$raw-content.txt.tmp"
      sleep 1
    done
    read -r med lo hi n < <(stats < "$raw-first-frame.txt.tmp")
    record android $f $a first_frame_ms_median "$med" "ms (min $lo, max $hi, n $n)"
    read -r med lo hi n < <(stats < "$raw-content.txt.tmp")
    record android $f $a content_ms_median "$med" "ms (min $lo, max $hi, n $n)"
    rm -f "$raw-first-frame.txt.tmp" "$raw-content.txt.tmp"

    # Memory after load (the chat: after 60 s, a message a second) and CPU
    # over that time.
    adb shell am force-stop $p; adb shell am start -W -n $p/$(activity $f) > /dev/null
    local wait=10; [ $a = chat ] && wait=60
    local pid t0 t1
    pid=$(adb shell pidof $p | tr -d '\r')
    t0=$(adb shell cat /proc/$pid/stat | awk '{print $14 + $15}')
    sleep $wait
    t1=$(adb shell cat /proc/$pid/stat | awk '{print $14 + $15}')
    adb shell dumpsys meminfo $p > "$raw-meminfo.txt"
    record android $f $a pss_mb "$(awk '/TOTAL PSS:/ {printf "%.1f", $3 / 1024; exit} /^ *TOTAL / {printf "%.1f", $2 / 1024; exit}' "$raw-meminfo.txt")" "MiB after ${wait} s"
    if [ $a = chat ]; then
      # clock ticks (100 a second) over the wait -> % of one core
      record android $f $a cpu_pct "$(python3 -c "print('%.2f' % (($t1 - $t0) / $wait))")" "% of one core over 60 s"
    fi

    # Scrolling: 40 flings, frame stats from gfxinfo. Flutter draws into
    # its own surface, so gfxinfo can't see its frames: SurfaceFlinger's
    # frame times are taken for every app too.
    if [ $a != counter ]; then
      local x=$((W / 2)) y1 y2
      if [ $a = chat ]; then y1=$((H * 3 / 10)); y2=$((H * 8 / 10)); else y1=$((H * 8 / 10)); y2=$((H * 3 / 10)); fi
      sleep 2
      adb shell dumpsys gfxinfo $p reset > /dev/null
      adb shell dumpsys SurfaceFlinger --latency-clear > /dev/null
      python3 "$ROOT/bench/sf_frames.py" start "$p" > "$raw-sf.txt" &
      local sfpid=$!
      adb shell "for i in \$(seq 1 40); do input swipe $x $y1 $x $y2 80; done"
      sleep 2
      kill $sfpid 2>/dev/null; wait $sfpid 2>/dev/null
      adb shell dumpsys gfxinfo $p > "$raw-gfxinfo.txt"
      local frames janky p50 p90 p99
      frames=$(sed -n 's/^Total frames rendered: //p' "$raw-gfxinfo.txt" | head -1)
      janky=$(sed -n 's/^Janky frames: [0-9]* (\(.*\)%)/\1/p' "$raw-gfxinfo.txt" | head -1)
      p50=$(sed -n 's/^50th percentile: \(.*\)ms/\1/p' "$raw-gfxinfo.txt" | head -1)
      p90=$(sed -n 's/^90th percentile: \(.*\)ms/\1/p' "$raw-gfxinfo.txt" | head -1)
      p99=$(sed -n 's/^99th percentile: \(.*\)ms/\1/p' "$raw-gfxinfo.txt" | head -1)
      record android $f $a gfx_frames "${frames:-0}" "frames (hwui)"
      record android $f $a gfx_janky_pct "${janky:-n/a}" "% janky (hwui)"
      record android $f $a gfx_p50_ms "${p50:-n/a}" "ms (hwui)"
      record android $f $a gfx_p90_ms "${p90:-n/a}" "ms (hwui)"
      record android $f $a gfx_p99_ms "${p99:-n/a}" "ms (hwui)"
      python3 "$ROOT/bench/sf_frames.py" summary < "$raw-sf.txt" | while read -r k v u; do
        record android $f $a "$k" "$v" "$u"
      done
    fi
    adb shell am force-stop $p
  done; done
}

# -------------------------------------------------------------------- iOS

ios() {
  local dev=${IOS_DEVICE:-} kind=simulator
  if [ -z "$dev" ]; then
    dev=$(xcrun simctl list devices booted | grep -oE '[0-9A-F-]{36}' | head -1)
  elif ! xcrun simctl list devices | grep -q "$dev"; then
    kind=phone
  fi
  [ -n "$dev" ] || { say "no booted simulator and no IOS_DEVICE: skipping iOS"; return; }
  local name
  if [ $kind = simulator ]; then
    name=$(xcrun simctl list devices | grep "$dev" | sed 's/ (.*//; s/^ *//')
  else
    name=$(xcrun devicectl list devices | grep "$dev" | awk '{print $1, $2}')
  fi
  OUT=${OUT_IOS:-$ROOT/bench/results/raw/$DATE-ios-$kind-$(echo "$name" | tr ' A-Z' '-a-z')}/round-$ROUND
  mkdir -p "$OUT"; CSV=$OUT/results.csv
  [ -f "$CSV" ] || echo "platform,framework,app,metric,value,unit" > "$CSV"
  { echo "device: $name ($dev, $kind)"; sw_vers; xcodebuild -version; sysctl -n machdep.cpu.brand_string; } > "$OUT/device.txt"
  say "== iOS: $name ($kind) -> $OUT"

  for f in $FRAMEWORKS; do for a in $APPS; do
    local p raw app
    p=$(package $f $a); raw=$OUT/$f-$a
    say "-- $f $a"
    # Size: the iPhone (arm64) release .app, unsigned for the competitors.
    app=$(device_app $f $a)
    if [ -d "$app" ]; then
      record ios $f $a app_iphone_mb "$(mb "$(bytes_of "$app")")" "MiB (.app, arm64 release)"
      (cd "$(dirname "$app")" && rm -f /tmp/bench-size.zip && zip -qry /tmp/bench-size.zip "$(basename "$app")")
      record ios $f $a app_iphone_zip_mb "$(mb "$(bytes_of /tmp/bench-size.zip)")" "MiB (.app zipped, about an .ipa)"
    fi
    if [ $kind = simulator ]; then
      app=$(sim_app $f $a)
      if [ -z "$app" ] || [ ! -d "$app" ]; then
        say "   no simulator release build for $f $a: no launch or memory numbers"
        continue
      fi
      xcrun simctl install "$dev" "$app" || continue
    else
      app=$(device_app $f $a)
      xcrun devicectl device install app --device "$dev" "$app" > /dev/null || continue
    fi

    # Cold start: terminate, launch, wait for the app's "content in N ms"
    # line (from process start to the first frame with content).
    : > "$raw-launch.txt"
    local log=$OUT/.console.txt
    for i in $(seq 0 "$RUNS"); do
      launch_ios "$kind" "$dev" "$p" "$log" 15
      if [ "$i" -gt 0 ]; then # run 0 warms up
        echo "run $i: $(grep -h 'content in' "$log" | head -1)" >> "$raw-launch.txt"
        grep -h 'content in' "$log" | head -1 | sed -E 's/.*content in ([0-9.]+) ms.*/\1/' >> "$raw-content.tmp"
      fi
      stop_ios "$kind" "$dev" "$p"; sleep 1
    done
    read -r med lo hi n < <(stats < "$raw-content.tmp")
    record ios $f $a content_ms_median "$med" "ms from process start (min $lo, max $hi, n $n)"
    rm -f "$raw-content.tmp"

    # Memory: footprint after load (the chat: after 60 s). The simulator
    # runs apps as Mac processes, so `footprint` reads them from outside.
    if [ $kind = simulator ]; then
      local wait=10; [ $a = chat ] && wait=60
      launch_ios "$kind" "$dev" "$p" "$log" "$wait"
      local pid
      pid=$(xcrun simctl spawn "$dev" launchctl list | awk -v p="$p" '$3 ~ p {print $1; exit}')
      footprint -f bytes "$pid" > "$raw-footprint.txt" 2>&1
      record ios $f $a footprint_mb "$(sed -nE 's/.*Footprint: ([0-9]+) B.*/\1/p' "$raw-footprint.txt" | head -1 | python3 -c 'import sys; print("%.1f" % (int(sys.stdin.read() or 0) / 1048576))')" "MiB after ${wait} s (simulator)"
      stop_ios "$kind" "$dev" "$p"
    fi
  done; done
}

launch_ios() { # kind device bundle log seconds: launch, wait for content (or the seconds)
  local kind=$1 dev=$2 p=$3 log=$4 secs=$5
  : > "$log"
  if [ "$kind" = simulator ]; then
    xcrun simctl terminate "$dev" "$p" 2>/dev/null
    xcrun simctl launch --console-pty "$dev" "$p" > "$log" 2>&1 &
  else
    xcrun devicectl device process launch --console --terminate-existing --device "$dev" "$p" > "$log" 2>&1 &
  fi
  local t=0
  while [ $t -lt $((secs * 5)) ]; do
    [ "$secs" -le 15 ] && grep -q 'content in' "$log" && break
    sleep 0.2; t=$((t + 1))
  done
}

stop_ios() {
  if [ "$1" = simulator ]; then xcrun simctl terminate "$2" "$3" 2>/dev/null
  else pkill -f "devicectl device process launch.*$3" 2>/dev/null; fi
  wait 2>/dev/null
}

# ------------------------------------------------------------------- main

if has build; then
  for f in $FRAMEWORKS; do for a in $APPS; do build $f $a || say "BUILD FAILED: $f $a"; done; done
fi
for ROUND in $(seq "${FIRST_ROUND:-1}" $((${FIRST_ROUND:-1} + ROUNDS - 1))); do
  has android && android
  has ios && ios
done
# The tables: the median of the rounds, per device.
for d in $(ls -d "$ROOT"/bench/results/raw/$DATE-*/ 2>/dev/null); do
  say "== $d"
  python3 "$ROOT/bench/summarize.py" "$d"round-*/results.csv
done
say "done"
