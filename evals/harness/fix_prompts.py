#!/usr/bin/env python3
"""Writes prompt.md for the "fix from a compiler error" tasks (the ones with
an intent.md): makes the project as the runner does, runs `twila check` on
the broken starter, and pastes its output into the prompt, as a developer
pasting an error into a chat would. Run it again after an error message
changes: python3 evals/harness/fix_prompts.py [path/to/twila]
"""

import os
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TASKS = os.path.join(ROOT, "evals", "tasks")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import eval as runner  # noqa: E402

twila = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "target", "release", "twila")

for tid in sorted(os.listdir(TASKS)):
    d = os.path.join(TASKS, tid)
    intent = os.path.join(d, "intent.md")
    if not os.path.exists(intent):
        continue
    work = tempfile.mkdtemp(prefix="twila-fix-")
    try:
        subprocess.run([twila, "new", "app"], cwd=work, capture_output=True, check=True)
        proj = os.path.join(work, "app")
        runner.copy_tree(os.path.join(d, "starter", "twila"), proj)
        r = subprocess.run([twila, "check"], cwd=proj, capture_output=True, text=True)
        out = (r.stdout + r.stderr).strip()
        if r.returncode == 0:
            raise SystemExit(f"{tid}: the starter checks; it should fail")
    finally:
        shutil.rmtree(work, ignore_errors=True)
    with open(intent) as fh:
        what = fh.read().strip()
    prompt = (
        "`twila check` fails on my app and I can't see why. Here's what it says:\n\n"
        f"```\n{out}\n```\n\n"
        f"What it should do: {what}\n\n"
        "Fix it so it checks and works like that. Don't rewrite the parts that are fine.\n"
    )
    with open(os.path.join(d, "prompt.md"), "w") as fh:
        fh.write(prompt)
    print(f"{tid}: {out.count('error[')} errors")
