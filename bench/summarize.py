#!/usr/bin/env python3
"""Markdown tables from bench/compare.sh's results.csv files.

  bench/summarize.py bench/results/raw/<run>/results.csv [more runs ...]

With several runs (rounds on the same device), each number is the median
of the rounds' numbers; the range across rounds follows in brackets.
"""
import csv
import statistics
import sys
from collections import defaultdict

FRAMEWORKS = ["twila", "react-native", "flutter", "kmp", "nitro-ui", "exact"]
NAMES = {"twila": "Twila", "react-native": "React Native", "flutter": "Flutter", "kmp": "Compose Multiplatform",
         "nitro-ui": "Nitro UI", "exact": "Exact"}
METRICS = [
    ("apk_arm64_mb", "APK, arm64 (MiB)"),
    ("app_iphone_mb", "iPhone .app (MiB)"),
    ("app_iphone_zip_mb", "iPhone .app zipped (MiB)"),
    ("first_frame_ms_median", "Cold start, first frame (ms)"),
    ("content_ms_median", "Cold start, content (ms)"),
    ("pss_mb", "Memory, PSS (MiB)"),
    ("footprint_mb", "Memory, footprint (MiB)"),
    ("cpu_pct", "CPU, % of one core over 60 s"),
    ("gfx_janky_pct", "Flinging: janky frames, gfxinfo (%)"),
    ("gfx_p90_ms", "Flinging: p90 frame time, gfxinfo (ms)"),
    ("sf_late_pct", "Flinging: late frames, SurfaceFlinger (%)"),
    ("sf_p90_ms", "Flinging: p90 between frames, SurfaceFlinger (ms)"),
    ("sf_p99_ms", "Flinging: p99 between frames, SurfaceFlinger (ms)"),
]


def main(paths):
    # Only what these runs measured gets a column.
    global FRAMEWORKS
    values = defaultdict(list)  # (app, metric, framework) -> [value per run]
    apps = []
    for p in paths:
        with open(p) as f:
            for row in csv.DictReader(f):
                if row["app"] not in apps:
                    apps.append(row["app"])
                try:
                    v = float(row["value"])
                except ValueError:
                    continue
                # gfxinfo can't see Flutter's frames: no number, not zero.
                if row["metric"].startswith("gfx_") and row["framework"] == "flutter":
                    continue
                values[(row["app"], row["metric"], row["framework"])].append(v)
    FRAMEWORKS = [f for f in FRAMEWORKS if any(k[2] == f for k in values)]
    for app in apps:
        print(f"\n#### {app}\n")
        print("| Metric | " + " | ".join(NAMES[f] for f in FRAMEWORKS) + " |")
        print("|---|" + "---|" * len(FRAMEWORKS))
        for key, label in METRICS:
            cells = []
            for f in FRAMEWORKS:
                v = values.get((app, key, f))
                if not v:
                    cells.append("n/a")
                elif len(v) == 1:
                    cells.append(f"{v[0]:g}")
                else:
                    cells.append(f"{statistics.median(v):g} ({min(v):g}-{max(v):g})")
            if any(c != "n/a" for c in cells):
                print(f"| {label} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main(sys.argv[1:])
