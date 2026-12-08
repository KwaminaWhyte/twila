#!/bin/bash
# 100 rounds: launch, read the check, start writing, kill at a random moment.
S=RFCX31B1WCX; P=dev.twila.app.durable; prev=0; bad=0; lost=0
for i in $(seq 1 101); do
  adb -s $S shell am start -W -n $P/.MainActivity >/dev/null; sleep 1.5
  st=""
  for t in 1 2 3; do
    adb -s $S shell uiautomator dump /data/local/tmp/u.xml >/dev/null 2>&1
    st=$(adb -s $S shell cat /data/local/tmp/u.xml 2>/dev/null | grep -oE 'text="(OK|BROKEN)[^"]*"' | head -1)
    [ -n "$st" ] && break; sleep 1
  done
  n=$(echo "$st" | grep -oE '[0-9]+' | head -1)
  case "$st" in *BROKEN*) bad=$((bad+1));; "") echo "round $i: could not read screen"; continue;; esac
  [ "${n:-0}" -lt "$prev" ] && lost=$((lost+1))
  echo "round $i: $st"
  prev=${n:-0}
  [ $i -eq 101 ] && break
  adb -s $S shell input tap 540 350
  sleep $(python3 -c 'import random;print(round(random.uniform(0.3,2.0),2))')
  adb -s $S shell am force-stop $P
done
echo "DONE: kills=100 broken=$bad went_backwards=$lost last_n=$prev"
