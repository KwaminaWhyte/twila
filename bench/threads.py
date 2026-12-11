#!/usr/bin/env python3
"""Per-thread CPU from bench/android_phone.sh cpu's thread snapshots.

    threads.py <dir> <label>   ->  thread, ticks over the run (median of runs)

Thread names are as the kernel keeps them (15 characters); the app's main
thread carries the end of the package name.
"""
import glob
import re
import statistics
import sys
from collections import defaultdict

d, label = sys.argv[1], sys.argv[2]
per = defaultdict(list)
runs = sorted(glob.glob(f"{d}/{label}-threads0-*.txt"))
for f0 in runs:
    f1 = f0.replace("threads0", "threads1")
    read = lambda f: {l.split()[0]: (l.split()[1], int(l.split()[2])) for l in open(f) if l.strip()}
    a, b = read(f0), read(f1)
    run = defaultdict(int)
    for tid, (name, t) in b.items():
        # binder and worker threads: one row for each kind
        name = re.sub(r"[:_-]\d+(_\d+)?$", "", name)
        run[name] += t - a.get(tid, (name, 0))[1]
    for name, t in run.items():
        per[name].append(t)
for name, ts in sorted(per.items(), key=lambda kv: -statistics.median(kv[1])):
    m = statistics.median(ts + [0] * (len(runs) - len(ts)))
    if m > 0:
        print(f"{name:20s} {m:6.0f} ticks  ({', '.join(map(str, ts))})")
