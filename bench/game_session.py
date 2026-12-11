#!/usr/bin/env python3
"""A robot play session of a game on an Android phone (Phase 6 exit run).

  game_session.py <package> <seconds> <outdir> [--again X,Y ...]

Set ANDROID_SERIAL to pick the phone. With the game already showing, it
plays for <seconds>: a finger drags left and right across the bottom of the
screen (`input swipe`), and every cycle taps each X,Y given: where the game
over screen's "Play again" button can be (in the game a tap is one more
touch).
Meanwhile it records:

  <outdir>/sf-frames.txt   every presented frame of the app's SurfaceView
                           layers (SurfaceFlinger --latency), "layer time_ns"
  <outdir>/meminfo.txt     `dumpsys meminfo` every 5 s
  <outdir>/cpu.txt         utime + stime ticks from /proc/<pid>/stat, every 5 s

and prints a summary. A game's canvas is a SurfaceView made afresh for
each round, so the layer is looked up again on every poll.
"""
import os
import re
import statistics
import subprocess
import sys
import threading
import time


def adb(*args):
    return subprocess.run(["adb", "shell", *args], capture_output=True, text=True).stdout


def layers(package):
    """The app's SurfaceView buffer layers (the "(BLAST)" ones hold the
    frames). Newer Android lists `RequestedLayerState{<name> parentId=...}`;
    older lists the bare name."""
    out = []
    for line in adb("dumpsys", "SurfaceFlinger", "--list").splitlines():
        line = line.strip()
        m = re.match(r"RequestedLayerState\{(.*?) parentId=", line)
        name = m.group(1) if m else line
        if package in name and "SurfaceView[" in name and "(BLAST)" in name \
                and not name.startswith("Background for"):
            out.append(name)
    return out


def frames(package, stop, out):
    seen = set()
    period = None
    while not stop.is_set():
        for name in layers(package):
            lines = adb("dumpsys", "SurfaceFlinger", "--latency", "'%s'" % name).splitlines()
            if lines and period is None:
                period = lines[0].strip()
                out.write("# period %s\n" % period)
            for line in lines[1:]:
                cols = line.split()
                if len(cols) == 3 and cols[1] not in ("0", "9223372036854775807"):
                    t = int(cols[1])
                    if (name, t) not in seen:
                        seen.add((name, t))
                        out.write("%s\t%d\n" % (name, t))
        out.flush()
        time.sleep(0.4)


def sampler(package, stop, mem, cpu):
    pid = adb("pidof", package).strip()
    while not stop.is_set():
        stamp = time.time()
        text = adb("dumpsys", "meminfo", package)
        mem.write("=== %.1f\n%s\n" % (stamp, text))
        stat = adb("cat", "/proc/%s/stat" % pid).split()
        if len(stat) > 15:
            cpu.write("%.3f %s %s\n" % (stamp, stat[13], stat[14]))
        mem.flush()
        cpu.flush()
        stop.wait(5)


def robot(seconds, again):
    end = time.time() + seconds
    left = True
    while time.time() < end:
        a, b = (200, 880) if left else (880, 200)
        adb("input", "swipe", str(a), "1750", str(b), "1750", "450")
        left = not left
        if left:
            for x, y in again:
                adb("input", "tap", str(x), str(y))


def pss_mb(text):
    m = re.search(r"TOTAL PSS:\s+(\d+)", text) or re.search(r"^\s*TOTAL\s+(\d+)", text, re.M)
    return int(m.group(1)) / 1024 if m else None


def summary(outdir, seconds):
    period = 8_333_333
    by_layer = {}
    for line in open(os.path.join(outdir, "sf-frames.txt")):
        if line.startswith("# period "):
            period = int(line.split()[2]) or period
            continue
        name, t = line.rstrip("\n").rsplit("\t", 1)
        by_layer.setdefault(name, []).append(int(t))
    gaps = []
    for name, times in sorted(by_layer.items()):
        times.sort()
        g = [(b - a) / 1e6 for a, b in zip(times, times[1:])]
        # A gap over 100 ms is between rounds (the game over screen).
        g = [x for x in g if x <= 100]
        print("layer %s: %d frames" % (name, len(times)))
        gaps += g
    if len(gaps) < 10:
        print("too few frames")
        return
    gaps.sort()
    q = lambda p: gaps[min(len(gaps) - 1, int(p * len(gaps)))]
    busy = sum(gaps) / 1000
    print("refresh period %.2f ms" % (period / 1e6))
    print("frames %d over %.1f s of play: %.1f fps" % (len(gaps), busy, len(gaps) / busy))
    print("interval p50 %.2f ms, p90 %.2f ms, p99 %.2f ms, max %.2f ms" % (
        statistics.median(gaps), q(0.90), q(0.99), gaps[-1]))
    late = sum(1 for g in gaps if g > 1.5 * period / 1e6)
    print("over 1.5 refresh periods (%.1f ms): %d (%.2f %%)" % (1.5 * period / 1e6, late, 100 * late / len(gaps)))
    miss60 = sum(1 for g in gaps if g > 25.0)
    print("over 25 ms (a missed frame at 60 fps): %d (%.2f %%)" % (miss60, 100 * miss60 / len(gaps)))
    text = open(os.path.join(outdir, "meminfo.txt")).read()
    pss = [p for p in (pss_mb(chunk) for chunk in text.split("=== ")[1:]) if p]
    if pss:
        print("PSS MB: min %.1f, max %.1f, last %.1f (%d samples)" % (min(pss), max(pss), pss[-1], len(pss)))
    cpu = [l.split() for l in open(os.path.join(outdir, "cpu.txt"))]
    if len(cpu) > 1:
        dt = float(cpu[-1][0]) - float(cpu[0][0])
        ticks = sum(map(int, cpu[-1][1:])) - sum(map(int, cpu[0][1:]))
        print("CPU %.1f %% of one core (%d ticks in %.1f s)" % (ticks / dt, ticks, dt))


def main():
    package, seconds, outdir = sys.argv[1], float(sys.argv[2]), sys.argv[3]
    again = [tuple(map(int, sys.argv[i + 1].split(",")))
             for i, a in enumerate(sys.argv) if a == "--again"]
    if package == "--summary":
        summary(outdir, seconds)
        return
    os.makedirs(outdir, exist_ok=True)
    stop = threading.Event()
    with open(os.path.join(outdir, "sf-frames.txt"), "w") as f, \
            open(os.path.join(outdir, "meminfo.txt"), "w") as mem, \
            open(os.path.join(outdir, "cpu.txt"), "w") as cpu:
        threads = [threading.Thread(target=frames, args=(package, stop, f)),
                   threading.Thread(target=sampler, args=(package, stop, mem, cpu))]
        for t in threads:
            t.start()
        robot(seconds, again)
        stop.set()
        for t in threads:
            t.join()
    summary(outdir, seconds)


if __name__ == "__main__":
    main()
