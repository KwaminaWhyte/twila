# Shared by each showcase app's store/screenshots.sh: start the app on the
# Android emulator (or phone) adb sees, drive it with `twila drive`, and
# save Play Store screenshots with `adb screencap`.
#
# Needs: an emulator or phone (`adb devices`), the Twila Android dev host
# installed on it (`twila doctor`), and `twila` on PATH (or TWILA=path).
# The screen is set to 1080 x 1920 (9:16) while it runs, and put back after:
# Play wants at least 1080 px, and the long side no more than twice the short.
#
# DRY=1 sh store/screenshots.sh runs the same steps headless, with no
# phone, to check them before a real run: no pictures are taken.

set -eu

TWILA=${TWILA:-twila}
OUT="store/screenshots"

# Run from the app's project folder (the one holding twila.toml).
cd "$(dirname "$0")/.."
mkdir -p "$OUT"

drive() {
  "$TWILA" drive "$@"
}

# A clean status bar: full battery and signal, no notifications, 12:00.
clean_status_bar() {
  adb shell wm size 1080x1920
  adb shell settings put global sysui_demo_allowed 1
  adb shell am broadcast -a com.android.systemui.demo -e command enter >/dev/null
  adb shell am broadcast -a com.android.systemui.demo -e command clock -e hhmm 1200 >/dev/null
  adb shell am broadcast -a com.android.systemui.demo -e command battery -e level 100 -e plugged false >/dev/null
  adb shell am broadcast -a com.android.systemui.demo -e command network -e wifi show -e level 4 >/dev/null
  adb shell am broadcast -a com.android.systemui.demo -e command notifications -e visible false >/dev/null
}

restore_status_bar() {
  adb shell wm size reset >/dev/null || true
  adb shell am broadcast -a com.android.systemui.demo -e command exit >/dev/null || true
  adb shell cmd uimode night no >/dev/null || true
}

shot() {
  sleep 1
  adb exec-out screencap -p > "$OUT/$1.png"
  echo "saved $OUT/$1.png"
}

DEV_PID=""
start_app() {
  # A fresh start: what an earlier run stored (a cart, notes) would change
  # the pictures and the steps.
  adb shell pm clear dev.twila.devhost >/dev/null 2>&1 || true
  "$TWILA" dev --android >/tmp/twila-screenshots-dev.log 2>&1 &
  DEV_PID=$!
  trap 'kill $DEV_PID 2>/dev/null || true; restore_status_bar' EXIT
  # Wait for the app to show its first screen.
  for _ in $(seq 1 90); do
    if "$TWILA" drive tree >/dev/null 2>&1; then
      return 0
    fi
    sleep 2
  done
  echo "the app didn't start: see /tmp/twila-screenshots-dev.log" >&2
  exit 1
}

if [ "${DRY:-}" = 1 ]; then
  adb() { :; }
  shot() { echo "(dry) would save $OUT/$1.png"; }
  start_app() { "$TWILA" drive launch app/app.twl >/dev/null; trap '"$TWILA" drive stop >/dev/null 2>&1 || true' EXIT; }
fi

adb get-state >/dev/null
clean_status_bar
adb shell cmd uimode night no >/dev/null
