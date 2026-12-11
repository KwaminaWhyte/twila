#!/usr/bin/env python3
"""Frames while flinging, from a Perfetto trace, for any framework.

    pip install perfetto
    fling_trace.py <package> trace.pftrace...

`bench/sf_frames.py` reads `dumpsys SurfaceFlinger --latency`, which stopped
naming layers usably in Android 16-17, and `gfxinfo` sees only frames
Android's UI toolkit draws (not Flutter's). A trace sees them all. Record it
with `bench/fling_trace.cfg` (see bench/results/2026-12-11-galaxy-scg25-android.md).

Per trace, one CSV row:

- frames: buffers the app queued (`queueBuffer` on RenderThread, or
  Flutter's `1.raster`);
- gaps between queued frames while the list moves (gaps over 100 ms are idle);
- long gaps: over 1.5 vsync periods; and the long gaps that don't span a
  finger going down. A touch stops a fling, so nothing moves until the
  finger has moved past the touch slop, and a toolkit that draws nothing
  then shows no gap a viewer could see;
- FrameTimeline (what SurfaceFlinger presented, from the app's own frames;
  not available for Flutter's surface): late presents and frames whose app
  work missed its deadline.
"""
import bisect
import os
import sys

from perfetto.trace_processor import TraceProcessor

REFRESH_HZ = float(os.environ.get("REFRESH_HZ", "120"))  # the display while flinging

HEADER = ("trace,times,frames,gap_p50_ms,gap_p99_ms,long_gaps,touch_downs,"
          "long_gaps_moving,long_gaps_moving_pct,ft_late_present,ft_app_deadline_missed,ft_app_missed_pct")


def one(pkg, path):
    tp = TraceProcessor(trace=path)
    q = lambda s: list(tp.query(s))
    upid = q(f"select upid from process where name = '{pkg}' order by upid desc limit 1")[0].upid
    ft = q(f"""select ts, dur, jank_type, present_type, layer_name from actual_frame_timeline_slice
        where upid = {upid}""")
    if len(ft) < 100:
        ft = []  # a stray frame or two of another surface (Flutter's activity)
    if ft:
        # What the screen showed: present times of the app's main layer.
        layers = {}
        for r in ft:
            layers[r.layer_name] = layers.get(r.layer_name, 0) + 1
        main = max(layers, key=layers.get)
        ft = [r for r in ft if r.layer_name == main]
        times, source = sorted(r.ts + r.dur for r in ft if r.present_type != "Dropped Frame"), "presented"
    else:
        # No FrameTimeline for this surface (Flutter): when frames were queued.
        times, source = sorted(r.ts for r in q(f"""
            select s.ts from slice s join thread_track tt on s.track_id = tt.id
            join thread t using (utid) left join slice p on s.parent_id = p.id
            where t.upid = {upid} and t.name in ('RenderThread', '1.raster') and s.name = 'queueBuffer'
              and (p.name is null or p.name != 'queueBuffer')""")), "queued"
    downs = sorted(r.ts for r in q(f"""
        select s.ts from slice s join thread_track tt on s.track_id = tt.id
        join thread t using (utid)
        where t.upid = {upid} and s.name like 'dispatchInputEvent MotionEvent DOWN%'"""))
    tp.close()
    period = 1e9 / REFRESH_HZ
    pairs = [(a, b) for a, b in zip(times, times[1:]) if b - a <= 100e6]
    gaps = sorted((b - a) / 1e6 for a, b in pairs)
    longs = [(a, b) for a, b in pairs if b - a > 1.5 * period]

    def touch_in(a, b):
        # Frames are pipelined: the one presented at `a` was drawn up to
        # three vsyncs before, so a touch then still stops what follows.
        i = bisect.bisect_left(downs, a - 3 * period)
        return i < len(downs) and downs[i] < b

    moving = [p for p in longs if not touch_in(*p)]
    g = lambda p: gaps[min(len(gaps) - 1, int(p * len(gaps)))] if gaps else float("nan")
    late = sum(r.present_type == "Late Present" for r in ft)
    app = sum(1 for r in ft if r.jank_type and "App Deadline Missed" in r.jank_type)
    n = max(len(gaps), 1)
    na = lambda v: v if ft else "n/a"
    return (f"{path.split('/')[-1]},{source},{len(times)},{g(.5):.2f},{g(.99):.2f},{len(longs)},"
            f"{len(downs)},{len(moving)},{100 * len(moving) / n:.2f},{na(late)},{na(app)},"
            f"{na(f'{100 * app / max(len(ft), 1):.2f}')}")


if __name__ == "__main__":
    print(HEADER)
    for path in sys.argv[2:]:
        print(one(sys.argv[1], path), flush=True)
