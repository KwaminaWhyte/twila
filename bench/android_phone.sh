#!/bin/bash
# Frames while flinging and CPU in the chat, on an Android phone, for any
# framework: what bench/results/2026-12-11-galaxy-scg25-android.md measured.
# The APKs must be installed already (bench/compare.sh build, adb install).
#
#   bench/android_phone.sh fling <package> <label> <out> [runs] [up|down]
#   bench/android_phone.sh trace <package> <label> <out> [runs] [up|down]
#   bench/android_phone.sh cpu   <package> <label> <out> [runs]
#   bench/android_phone.sh compile <package>
#
# fling: 40 flings (`input swipe`, 80 ms, 80 % to 30 % of the height; `down`
#   the other way) a run, `dumpsys gfxinfo` and `framestats` after each.
# trace: the same flings under a Perfetto trace (bench/fling_trace.cfg),
#   pulled to <out>/<label>-<run>.pftrace; read them with bench/fling_trace.py.
#   Tracing loads the phone: compare traced runs with traced runs only.
# cpu: launch, wait 5 s, then utime + stime of the process over 60 s
#   (WAIT=60), as % of one core, and each thread's share; PSS at the end.
# compile: launch once (profileinstaller writes the app's profile), then
#   compile it as Play or the phone's idle job would (`speed-profile`).
#
# ANDROID_SERIAL picks the phone.
set -u
cd "$(dirname "$0")/.."
ROOT=$PWD
S=${ANDROID_SERIAL:-$(adb devices | awk 'NR > 1 && $2 == "device" {print $1; exit}')}
A="adb -s $S"
step=$1; p=$2

launch() {
  $A shell input keyevent KEYCODE_WAKEUP
  $A shell am force-stop "$p"
  $A shell am start -W -n "$p/.MainActivity" > /dev/null
}

swipes() { # up|down
  local W H x y1 y2
  read -r W H < <($A shell wm size | tail -1 | sed 's/.*: //; s/x/ /' | tr -d '\r')
  x=$((W / 2))
  if [ "$1" = up ]; then y1=$((H * 8 / 10)); y2=$((H * 3 / 10)); else y1=$((H * 3 / 10)); y2=$((H * 8 / 10)); fi
  $A shell "for i in \$(seq 1 40); do input swipe $x $y1 $x $y2 80; done"
}

summary() { # gfxinfo file
  echo "$(grep -m1 '^Total frames' "$1") | $(grep -m1 '^Janky frames:' "$1") | $(grep -m1 'slow issue draw' "$1")"
}

case $step in
  fling|trace)
    label=$3; out=$4; runs=${5:-3}; dir=${6:-up}
    mkdir -p "$out"
    [ "$step" = trace ] && $A push "$ROOT/bench/fling_trace.cfg" /data/local/tmp/fling_trace.cfg > /dev/null
    for r in $(seq 1 "$runs"); do
      launch; sleep 4
      $A shell dumpsys gfxinfo "$p" reset > /dev/null
      if [ "$step" = trace ]; then
        $A shell rm -f /data/misc/perfetto-traces/bench.pftrace
        $A shell "cat /data/local/tmp/fling_trace.cfg | perfetto --txt -c - -o /data/misc/perfetto-traces/bench.pftrace --background" > /dev/null
        sleep 2
      fi
      swipes "$dir"
      sleep 2 # the last fling settles
      $A shell dumpsys gfxinfo "$p" > "$out/$label-gfx-$r.txt"
      if [ "$step" = trace ]; then
        while $A shell pidof perfetto > /dev/null; do sleep 1; done
        $A pull /data/misc/perfetto-traces/bench.pftrace "$out/$label-$r.pftrace" > /dev/null
      else
        $A shell dumpsys gfxinfo "$p" framestats > "$out/$label-framestats-$r.txt"
      fi
      echo "$label run $r: $(summary "$out/$label-gfx-$r.txt")"
    done
    $A shell am force-stop "$p";;
  cpu)
    label=$3; out=$4; runs=${5:-3}; wait=${WAIT:-60}
    mkdir -p "$out"
    threads() { # pid -> "tid name ticks"
      $A shell "for t in /proc/$1/task/*; do cat \$t/stat; done" | tr -d '\r' |
        awk '{ match($0, /\(.*\)/); n = substr($0, RSTART + 1, RLENGTH - 2); gsub(/ /, "_", n)
               split(substr($0, RSTART + RLENGTH + 1), f, " "); print $1, n, f[12] + f[13] }'
    }
    for r in $(seq 1 "$runs"); do
      launch; sleep 5
      pid=$($A shell pidof "$p" | tr -d '\r')
      t0=$($A shell cat /proc/$pid/stat | awk '{print $14 + $15}')
      threads "$pid" > "$out/$label-threads0-$r.txt"
      sleep "$wait"
      t1=$($A shell cat /proc/$pid/stat | awk '{print $14 + $15}')
      threads "$pid" > "$out/$label-threads1-$r.txt"
      $A shell dumpsys meminfo "$p" | grep -m1 "TOTAL PSS" > "$out/$label-pss-$r.txt"
      pct=$(python3 -c "print('%.2f' % (($t1 - $t0) / $wait))")
      echo "$label,$r,$t0,$t1,$wait,$pct" >> "$out/cpu.csv"
      echo "$label run $r: $pct % of one core over $wait s; $(tr -s ' ' < "$out/$label-pss-$r.txt")"
    done
    $A shell am force-stop "$p";;
  compile)
    launch; sleep 8
    $A shell am force-stop "$p"
    $A shell cmd package compile -m speed-profile -f "$p";;
  *) echo "usage: see the top of $0" >&2; exit 2;;
esac
