#!/bin/bash
# launch.sh setup | launch.sh rounds N
export PATH=$HOME/Library/Android/sdk/platform-tools:$PATH ANDROID_SERIAL=RFCX31B1WCX
cd "$(dirname "$0")"
P=dev.twila.perf; B=dev.twila.bench
APPS="$P.a7.hello $P.a8.hello $P.a7.list10k $P.a8.list10k $B.rn.list10k $B.flutter.bench_list10k $P.a7.chat $P.a8.chat $B.rn.chat $B.flutter.bench_chat"
act() { adb shell cmd package resolve-activity --brief "$1" | tail -1 | tr -d '\r'; }
if [ "$1" = speed ]; then for p in $APPS; do echo "$p $(adb shell cmd package compile -m speed -f $p | tr -d '\r') $(adb shell dumpsys package $p 2>/dev/null | grep -o 'arm64: \[status=[a-z-]*' | head -1)"; done; exit; fi
if [ "$1" = setup ]; then
  for v in a7 a8; do for a in hello list10k chat; do adb install -r $v-$a/app/build/outputs/apk/release/app-arm64-v8a-release.apk | tail -1; done; done
  for p in $APPS; do adb shell input keyevent KEYCODE_WAKEUP; adb shell am start -W -n "$(act $p)" >/dev/null; sleep 7; adb shell am force-stop $p
    echo "$p $(act $p) $(adb shell cmd package compile -m speed-profile -f $p | tr -d '\r') $(adb shell dumpsys package $p 2>/dev/null | grep -m1 -o 'status=[a-z-]*')"; done
  exit; fi
i=0; for r in $(seq 1 $2); do L=($APPS); n=${#L[@]}
  for k in $(seq 0 $((n-1))); do p=${L[$(( (k*3 + r) % n ))]}
    adb shell am force-stop $p; sleep 0.8; adb logcat -c
    am=$(adb shell am start -W -n "$(act $p)" | tr -d '\r' | sed -n 's/^TotalTime: //p'); d=""
    for _ in $(seq 1 25); do d=$(adb logcat -d -s ActivityTaskManager:I | grep "Fully drawn $p" | tail -1 | grep -oE '\+[0-9ms]+' ); [ -n "$d" ] && break; sleep 0.2; done
    ms=$(echo "$d" | sed -E 's/\+(([0-9]+)s)?([0-9]+)ms/\2 \3/' | awk 'NF==2{print $1*1000+$2} NF==1{print $1}')
    echo "$r,$p,$am,$ms" >> launch.csv; adb shell am force-stop $p
  done; echo "$r,$(adb shell dumpsys battery | grep -m1 -E '^ *temperature' | tr -dc 0-9),$(adb shell dumpsys thermalservice 2>/dev/null| grep -m1 'Thermal Status' | tr -dc 0-9)" >> temp.csv; done
