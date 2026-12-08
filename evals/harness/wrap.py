#!/usr/bin/env python3
"""Stands in for a tool (`twila`, `npx`, `flutter`, `dart`) on the agent's PATH.

It runs the real tool with the same arguments and output, and writes one line
of JSON per call to $EVAL_LOG. When the project's sources have changed since
the last call it also runs the framework's compile check quietly
($EVAL_CHECK, a JSON list) and logs whether it passed: that is how the runner
knows if the agent's first attempt compiled, whatever command it ran.
"""

import hashlib
import json
import os
import subprocess
import sys
import time

SKIP_DIRS = {"node_modules", ".dart_tool", "build", ".twila", ".git", "ios", "android", ".expo", "snapshots"}
SOURCE_EXT = (".twl", ".json", ".toml", ".ts", ".tsx", ".js", ".jsx", ".dart", ".yaml", ".arb")
# Calls that only read docs don't count as an attempt at the code.
QUIET = {"docs", "explain", "--version", "help", "--help", "-h"}


def source_hash(root):
    h = hashlib.sha256()
    for d, dirs, files in os.walk(root):
        dirs[:] = sorted(x for x in dirs if x not in SKIP_DIRS and not x.startswith("."))
        for f in sorted(files):
            if not f.endswith(SOURCE_EXT) or f in ("package-lock.json", "stored.lock"):
                continue
            p = os.path.join(d, f)
            h.update(os.path.relpath(p, root).encode())
            try:
                with open(p, "rb") as fh:
                    h.update(fh.read())
            except OSError:
                pass
    return h.hexdigest()[:16]


def seen_hashes(log):
    seen = set()
    try:
        with open(log) as fh:
            for line in fh:
                try:
                    e = json.loads(line)
                except ValueError:
                    continue
                if "check_rc" in e:
                    seen.add(e["hash"])
    except OSError:
        pass
    return seen


def main():
    name = sys.argv[1]
    args = sys.argv[2:]
    real = os.environ["EVAL_REAL_" + name.upper()]
    log = os.environ["EVAL_LOG"]
    project = os.environ["EVAL_PROJECT"]
    entry = {"t": round(time.time(), 2), "tool": name, "args": args}
    if not (args and args[0] in QUIET):
        hsh = source_hash(project)
        entry["hash"] = hsh
        if hsh != os.environ.get("EVAL_INITIAL_HASH") and hsh not in seen_hashes(log):
            check = json.loads(os.environ["EVAL_CHECK"])
            r = subprocess.run(check, cwd=project, capture_output=True, text=True)
            entry["check_rc"] = r.returncode
            entry["check_out"] = (r.stdout + r.stderr)[-4000:]
    rc = subprocess.call([real] + args)
    entry["rc"] = rc
    with open(log, "a") as fh:
        fh.write(json.dumps(entry) + "\n")
    sys.exit(rc)


if __name__ == "__main__":
    main()
