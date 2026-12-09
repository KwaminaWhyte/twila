#!/usr/bin/env python3
"""Frame times from SurfaceFlinger, for any Android app (bench/compare.sh).

`gfxinfo` sees only frames Android's own UI toolkit draws; Flutter draws
into a surface of its own. SurfaceFlinger presents every app's frames, so
its timestamps measure all of them the same way.

  sf_frames.py start <package>   poll the app's layer, print present times (ns)
  sf_frames.py summary < times   frame intervals: p50, p90, p99 and late frames
"""
import statistics
import subprocess
import sys
import time


def adb(*args):
    return subprocess.run(["adb", "shell", *args], capture_output=True, text=True).stdout


def layer(package):
    """The layer the app draws its frames into: a SurfaceView's (Flutter),
    else the activity's own."""
    names = [n.strip() for n in adb("dumpsys", "SurfaceFlinger", "--list").splitlines()]
    mine = [n for n in names if package in n]
    for pick in (lambda n: n.startswith("SurfaceView[") and "BLAST" in n,
                 lambda n: n.startswith("SurfaceView["),
                 lambda n: n.startswith(package + "/")):
        found = [n for n in mine if pick(n)]
        if found:
            return found[-1]
    return mine[-1] if mine else None


def start(package):
    name = layer(package)
    if not name:
        print("# no layer for " + package, flush=True)
        return
    print("# layer " + name, flush=True)
    seen = set()
    while True:
        out = adb("dumpsys", "SurfaceFlinger", "--latency", "'%s'" % name).splitlines()
        if out:
            print("# period " + out[0].strip(), flush=True)
        for line in out[1:]:
            cols = line.split()
            # desired present, actual present, frame ready; 0 or a huge
            # number while a frame is still pending
            if len(cols) == 3 and cols[1] not in ("0", "9223372036854775807"):
                t = int(cols[1])
                if t not in seen:
                    seen.add(t)
                    print(t, flush=True)
        time.sleep(0.5)


def summary():
    period, times = 16_666_667, []
    for line in sys.stdin:
        if line.startswith("# period "):
            period = int(line.split()[2]) or period
        elif line.strip() and not line.startswith("#"):
            times.append(int(line))
    times.sort()
    # Intervals while the list moves; a gap over 100 ms is the app idle.
    gaps = [(b - a) / 1e6 for a, b in zip(times, times[1:]) if (b - a) / 1e6 <= 100]
    if len(gaps) < 10:
        print("sf_frames %d frames (too few to judge)" % len(times))
        return
    gaps.sort()
    q = lambda p: gaps[min(len(gaps) - 1, int(p * len(gaps)))]
    late = sum(1 for g in gaps if g > 1.5 * period / 1e6)
    print("sf_frames %d frames (presented)" % (len(gaps) + 1))
    print("sf_p50_ms %.1f ms between frames" % statistics.median(gaps))
    print("sf_p90_ms %.1f ms between frames" % q(0.90))
    print("sf_p99_ms %.1f ms between frames" % q(0.99))
    print("sf_late_pct %.2f %% of frames over 1.5 refresh periods (%.1f ms)" % (100 * late / len(gaps), period / 1e6))


if __name__ == "__main__":
    if sys.argv[1:2] == ["start"]:
        try:
            start(sys.argv[2])
        except KeyboardInterrupt:
            pass
    else:
        summary()
