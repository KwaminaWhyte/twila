#!/usr/bin/env python3
"""The agent eval suite runner (docs/05-ai-native.md section 7, evals/README.md).

For each task in evals/tasks/ it makes a fresh project in a temp folder (as a
user would: `twila new`, plus the task's starter files), gives an AI agent the
task's prompt and nothing else but the project's AGENTS.md, lets it work, then
grades what it left: the compile check, and the task's grader tests.

  scripts/eval.sh --model claude-haiku-5-5            # every Twila task
  scripts/eval.sh --model claude-sonnet-5-5 --tasks 01,07,30-34 --jobs 4
  scripts/eval.sh --reference                         # grade the reference answers (no agent)
  scripts/eval.sh --framework rn --model ...          # React Native (Expo); needs node
  scripts/eval.sh --framework flutter --model ...     # Flutter; needs flutter
  scripts/eval.sh --summarize evals/results/raw/2026-12-08-twila-claude-haiku-5-5

Python 3 standard library only. The agent is the `claude` CLI in print mode.
"""

import argparse
import concurrent.futures
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EVALS = os.path.join(ROOT, "evals")
TASKS = os.path.join(EVALS, "tasks")
WRAP = os.path.join(EVALS, "harness", "wrap.py")
sys.path.insert(0, os.path.dirname(WRAP))
import wrap  # noqa: E402

# What the agent may use: file tools, and the framework's own command line.
FRAMEWORKS = {
    "twila": {
        "tools": ["twila"],
        "allowed": "Bash(twila:*)",
        "check": ["twila", "check"],
        "shell": "`twila`",
    },
    "rn": {
        "tools": ["npx", "npm"],
        "allowed": "Bash(npx:*) Bash(npm:*)",
        "check": ["npx", "tsc", "--noEmit"],
        "shell": "`npx` and `npm`",
    },
    "flutter": {
        "tools": ["flutter", "dart"],
        "allowed": "Bash(flutter:*) Bash(dart:*)",
        # Errors only: hints and deprecations compile, as they do for Twila.
        "check": ["flutter", "analyze", "--no-pub", "--no-fatal-infos", "--no-fatal-warnings"],
        "shell": "`flutter` and `dart`",
    },
}


def load_task(tid):
    d = os.path.join(TASKS, tid)
    with open(os.path.join(d, "task.json")) as fh:
        t = json.load(fh)
    t["id"] = tid
    t["dir"] = d
    with open(os.path.join(d, "prompt.md")) as fh:
        t["prompt"] = fh.read().strip()
    t.setdefault("frameworks", ["twila", "rn", "flutter"])
    t.setdefault("needs", [])
    t.setdefault("runs", [{"filter": "eval: "}])
    t.setdefault("source", [])
    return t


def pick_tasks(spec):
    ids = sorted(d for d in os.listdir(TASKS) if re.match(r"^\d\d-", d))
    if not spec:
        return ids
    want = set()
    for part in spec.split(","):
        part = part.strip()
        if "-" in part and part.replace("-", "").isdigit():
            a, b = part.split("-")
            want.update(f"{n:02d}" for n in range(int(a), int(b) + 1))
        else:
            want.add(part[:2])
    return [i for i in ids if i[:2] in want]


def copy_tree(src, dst):
    if not os.path.isdir(src):
        return
    for d, _, files in os.walk(src):
        rel = os.path.relpath(d, src)
        os.makedirs(os.path.join(dst, rel), exist_ok=True)
        for f in files:
            shutil.copy2(os.path.join(d, f), os.path.join(dst, rel, f))


def which(name, path):
    p = shutil.which(name, path=path)
    if not p:
        raise SystemExit(f"error: `{name}` isn't on the PATH")
    return p


def run(cmd, cwd, env=None, timeout=600):
    try:
        r = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout)
        return r.returncode, r.stdout + r.stderr
    except subprocess.TimeoutExpired as e:
        out = (e.stdout or b"").decode() if isinstance(e.stdout, bytes) else (e.stdout or "")
        return 124, out + "\n(timed out)"


def camel(slug):
    return "".join(w.capitalize() for w in slug.split("-")[1:] if w)


# ---------------------------------------------------------------- projects


def make_project(fw, task, work, env):
    """A fresh project as a user would start one, with the task's starter files."""
    name = camel(task["id"]) or "App"
    if fw == "twila":
        rc, out = run([env["EVAL_REAL_TWILA"], "new", name.lower()], work, env)
        proj = os.path.join(work, name.lower())
    elif fw == "rn":
        rc, out = run(["npx", "--yes", "create-expo-app@latest", name.lower(), "--template", "blank-typescript", "--yes"], work, env, timeout=900)
        proj = os.path.join(work, name.lower())
    else:
        rc, out = run(["flutter", "create", "--project-name", name.lower(), name.lower()], work, env, timeout=900)
        proj = os.path.join(work, name.lower())
    if rc != 0:
        raise RuntimeError(f"couldn't make the project: {out[-2000:]}")
    copy_tree(os.path.join(task["dir"], "starter", fw), proj)
    if fw != "twila" and not os.path.exists(os.path.join(proj, "AGENTS.md")):
        shutil.copy2(os.path.join(EVALS, "frameworks", fw, "AGENTS.md"), os.path.join(proj, "AGENTS.md"))
    return proj


def agent_prompt(fw, task):
    with open(os.path.join(EVALS, "frameworks", fw, "suffix.md")) as fh:
        suffix = fh.read().strip()
    return task["prompt"] + "\n\n" + suffix + "\n"


def run_agent(fw, task, proj, env, args, record):
    with open(os.path.join(proj, "AGENTS.md")) as fh:
        agents = fh.read()
    # How this session is set up, as a user's own permission settings would
    # make it: without it the agent loses turns to refused shell commands.
    system = (
        "In this session the shell runs only " + FRAMEWORKS[fw]["shell"] + " commands: one command per call, "
        "with no `;`, `&&`, pipes or redirects. Look at files with the Read, Glob and Grep tools; "
        "they work inside the project folder. A command's long output is saved to a file you can Read.\n\n"
        "Contents of AGENTS.md in the project folder (project instructions, checked into the codebase):\n\n" + agents
    )
    cmd = [
        args.claude, "-p", agent_prompt(fw, task),
        "--model", args.model,
        "--output-format", "json",
        "--tools", "Read,Edit,Write,Glob,Grep,Bash",
        "--allowedTools", "Read Edit Write Glob Grep " + FRAMEWORKS[fw]["allowed"],
        "--permission-mode", "dontAsk",
        # Nothing of this machine's own setup: no user CLAUDE.md, skills, hooks
        # or MCP servers, and file tools only in the project.
        "--safe-mode", "--restricted", "--strict-mcp-config",
        "--no-session-persistence",
        "--append-system-prompt", system,
        "--max-budget-usd", str(args.budget),
    ]
    if args.effort:
        cmd += ["--effort", args.effort]
    start = time.time()
    try:
        r = subprocess.run(cmd, cwd=proj, env=env, capture_output=True, text=True, timeout=args.timeout, stdin=subprocess.DEVNULL)
        out, rc = r.stdout, r.returncode
        err = r.stderr
    except subprocess.TimeoutExpired as e:
        out = e.stdout.decode() if isinstance(e.stdout, bytes) else (e.stdout or "")
        rc, err = 124, "timed out"
    record["wall_s"] = round(time.time() - start, 1)
    record["agent_rc"] = rc
    try:
        j = json.loads(out)
    except ValueError:
        j = {"raw": out[-4000:], "stderr": err[-2000:]}
    record["agent"] = {
        k: j.get(k)
        for k in ("num_turns", "total_cost_usd", "is_error", "subtype", "stop_reason", "terminal_reason", "duration_ms", "result")
    }
    usage = j.get("usage") or {}
    record["agent"]["tokens_in"] = (usage.get("input_tokens") or 0) + (usage.get("cache_read_input_tokens") or 0) + (usage.get("cache_creation_input_tokens") or 0)
    record["agent"]["tokens_out"] = usage.get("output_tokens")
    record["agent"]["denied"] = [
        (d.get("tool_input") or {}).get("command") or d.get("tool_name") for d in (j.get("permission_denials") or [])
    ]
    if "raw" in j:
        record["agent"]["raw"] = j["raw"]
        record["agent"]["stderr"] = j["stderr"]


# ---------------------------------------------------------------- grading

CODE = re.compile(r"\b[EW]\d{4}\b")


def first_try(log, final_ok):
    """Whether the agent's first attempt compiled: the compile check of the
    sources as they were at its first tool call after changing them."""
    tries = []
    try:
        with open(log) as fh:
            for line in fh:
                e = json.loads(line)
                if "check_rc" in e:
                    tries.append(e)
    except OSError:
        pass
    if not tries:
        return {"first_try": final_ok, "observed": False, "attempts": 0, "failed_before_pass": 0, "first_codes": []}
    failed = 0
    for e in tries:
        if e["check_rc"] == 0:
            break
        failed += 1
    return {
        "first_try": tries[0]["check_rc"] == 0,
        "observed": True,
        "attempts": len(tries),
        "failed_before_pass": failed,
        "first_codes": sorted(set(CODE.findall(tries[0].get("check_out", "")))) if tries[0]["check_rc"] else [],
        "first_errors": tries[0].get("check_out", "")[-1500:] if tries[0]["check_rc"] else "",
    }


DECL = r"^(\s*)(pub\s+)?((?:stored\s+)?(?:screen|component|type|enum|entity|fn|game))\s+{name}\b"


def wire_grader(task, proj):
    """Puts the task's grader tests in the app as app/eval_grader.twl,
    importing the names it needs from wherever the agent declared them."""
    app = os.path.join(proj, "app")
    uses, missing = [], []
    for name in task["needs"]:
        pat = re.compile(DECL.format(name=re.escape(name)), re.M)
        found = None
        for d, _, files in os.walk(app):
            for f in sorted(files):
                if not f.endswith(".twl") or f == "eval_grader.twl":
                    continue
                p = os.path.join(d, f)
                with open(p) as fh:
                    src = fh.read()
                m = pat.search(src)
                if m:
                    if not m.group(2):
                        # The grader imports it, so it must be `pub`.
                        src = src[: m.start(3)] + "pub " + src[m.start(3):]
                        with open(p, "w") as fh:
                            fh.write(src)
                    found = p
                    break
            if found:
                break
        if not found:
            missing.append(name)
            continue
        rel = os.path.relpath(found, app)[: -len(".twl")]
        uses.append(f'use "./{rel}" {{ {name} }}')
    with open(os.path.join(task["dir"], "grader.twl")) as fh:
        body = fh.read()
    with open(os.path.join(app, "eval_grader.twl"), "w") as fh:
        fh.write("\n".join(uses) + "\n\n" + body.rstrip() + "\n\npub fn evalGrader() -> Bool {\n  true\n}\n")
    with open(os.path.join(app, "app.twl"), "a") as fh:
        fh.write('\nuse "./eval_grader" { evalGrader }\n')
    return missing


RESULT = re.compile(r"(?:✗ (\d+) failed, )?(\d+) passed")


def count_tests(text):
    m = None
    for m in RESULT.finditer(text):
        pass
    if not m:
        return None
    return int(m.group(2)), int(m.group(1) or 0)


def grade_twila(task, proj, env, record):
    tw = env["EVAL_REAL_TWILA"]
    rc, out = run([tw, "check"], proj, env)
    record["compiles"] = rc == 0
    record["final_errors"] = "" if rc == 0 else out[-1500:]
    record["final_codes"] = [] if rc == 0 else sorted(set(CODE.findall(out)))
    rc, out = run([tw, "test"], proj, env)
    own = count_tests(out)
    record["own_tests"] = {"passed": own[0], "failed": own[1]} if own else None
    # Checks on the source (where behaviour can't show in a headless test).
    src = ""
    for d, _, files in os.walk(proj):
        if any(s in d for s in ("/.twila", "/snapshots")):
            continue
        for f in files:
            if f.endswith((".twl", ".json", ".toml")) and f != "eval_grader.twl":
                with open(os.path.join(d, f), errors="replace") as fh:
                    src += fh.read() + "\n"
    record["source_checks"] = [
        {"why": s["why"], "ok": re.search(s["pattern"], src, re.M) is not None} for s in task["source"]
    ]
    with open(os.path.join(task["dir"], "grader.twl")) as fh:
        total = len(re.findall(r'^test "eval', fh.read(), re.M))
    record["grader_total"] = total + len(task["source"])
    passed = sum(1 for s in record["source_checks"] if s["ok"])
    missing = wire_grader(task, proj)
    record["grader_missing"] = missing
    rc, out = run([tw, "check"], proj, env)
    if rc != 0:
        record["grader_note"] = "the grader didn't compile against this app: " + out[-1500:]
    else:
        notes = []
        for r in task["runs"]:
            cmd = [tw, "test", "--filter", r["filter"]]
            if r.get("mocks"):
                cmd += ["--mocks", os.path.join(task["dir"], r["mocks"])]
            rc, out = run(cmd, proj, env)
            c = count_tests(out)
            if c:
                passed += c[0]
            if rc != 0:
                notes.append(out[-2500:])
        if notes:
            record["grader_note"] = "\n".join(notes)
    record["grader_passed"] = passed
    record["passed"] = record["compiles"] and passed == record["grader_total"]


def grade_other(fw, task, proj, env, record):
    rc, out = run(FRAMEWORKS[fw]["check"], proj, env, timeout=900)
    record["compiles"] = rc == 0
    record["final_errors"] = "" if rc == 0 else out[-1500:]
    record["grader_total"] = 1
    record["grader_passed"] = 1 if rc == 0 else 0
    if fw == "rn":
        rc, out = run(["npx", "expo", "lint"], proj, env, timeout=900)
        record["lint"] = rc == 0
    record["passed"] = record["compiles"]


# ---------------------------------------------------------------- one task


def eval_task(fw, tid, args, out_dir):
    task = load_task(tid)
    record = {"task": tid, "title": task["title"], "category": task["category"], "framework": fw,
              "model": "reference" if args.reference else ("untouched" if args.untouched else args.model)}
    if fw not in task["frameworks"]:
        record["skipped"] = f"no {fw} version of this task (it needs starter code in {fw})"
        return record
    work = tempfile.mkdtemp(prefix=f"twila-eval-{tid}-")
    try:
        bindir = os.path.join(work, "bin")
        os.makedirs(bindir)
        env = dict(os.environ)
        path = env.get("PATH", "")
        for tool in FRAMEWORKS[fw]["tools"]:
            real = args.twila if tool == "twila" else which(tool, path)
            env["EVAL_REAL_" + tool.upper()] = real
            stub = os.path.join(bindir, tool)
            with open(stub, "w") as fh:
                fh.write(f'#!/bin/sh\nexec python3 "{WRAP}" {tool} "$@"\n')
            os.chmod(stub, 0o755)
        proj = make_project(fw, task, work, env)
        env.update({
            "PATH": bindir + os.pathsep + path,
            "EVAL_LOG": os.path.join(work, "calls.jsonl"),
            "EVAL_PROJECT": proj,
            "EVAL_INITIAL_HASH": wrap.source_hash(proj),
            "EVAL_CHECK": json.dumps([env["EVAL_REAL_" + FRAMEWORKS[fw]["check"][0].upper()]] + FRAMEWORKS[fw]["check"][1:]),
        })
        before = None
        if args.regrade:
            # The agent's app as kept from its run, graded again (after a
            # grader fix); what the agent did stays as recorded.
            with open(os.path.join(out_dir, tid + ".json")) as fh:
                before = json.load(fh)
            kept = os.path.join(out_dir, tid)
            for sub in os.listdir(kept):
                dst = os.path.join(proj, sub)
                if os.path.isdir(dst):
                    shutil.rmtree(dst)
                src = os.path.join(kept, sub)
                if os.path.isdir(src):
                    copy_tree(src, dst)
                else:
                    shutil.copy2(src, dst)
            for key in ("model", "agent", "wall_s"):
                if key in before:
                    record[key] = before[key]
        elif args.reference:
            copy_tree(os.path.join(task["dir"], "reference", fw), proj)
            record["wall_s"] = 0
        elif args.untouched:
            record["wall_s"] = 0
        else:
            run_agent(fw, task, proj, env, args, record)
        # Keep what the agent made, for triage.
        keep = os.path.join(out_dir, tid)
        if not before:
            shutil.rmtree(keep, ignore_errors=True)
        for sub in ([] if before else (["app", "locales", "mocks", "twila.toml"] if fw == "twila" else ["src", "app", "lib", "test"])):
            s = os.path.join(proj, sub)
            if os.path.isdir(s):
                copy_tree(s, os.path.join(keep, sub))
            elif os.path.isfile(s):
                os.makedirs(keep, exist_ok=True)
                shutil.copy2(s, os.path.join(keep, sub))
        if fw == "twila":
            grade_twila(task, proj, env, record)
        else:
            grade_other(fw, task, proj, env, record)
        if before:
            for key in ("first_try", "observed", "attempts", "failed_before_pass", "first_codes", "first_errors", "calls"):
                if key in before:
                    record[key] = before[key]
            record["regraded"] = True
        else:
            record.update(first_try(env["EVAL_LOG"], record["compiles"]))
        if not before and os.path.exists(env["EVAL_LOG"]):
            with open(env["EVAL_LOG"]) as fh:
                calls = [json.loads(line) for line in fh]
            record["calls"] = [" ".join([c["tool"]] + c["args"])[:120] for c in calls]
    except Exception as e:  # a broken task shouldn't stop the suite
        record["error"] = f"{type(e).__name__}: {e}"
        record["passed"] = False
    finally:
        if not args.keep:
            shutil.rmtree(work, ignore_errors=True)
        else:
            record["work"] = work
    text = scrub(json.dumps(record, indent=2))
    with open(os.path.join(out_dir, tid + ".json"), "w") as fh:
        fh.write(text)
    return json.loads(text)


def scrub(text):
    """Results are committed: this machine's temp and home folders become
    `$TMP` and `~`, so they say nothing about whoever ran them."""
    tmp = os.path.realpath(tempfile.gettempdir())
    for t in sorted({tmp, tmp.removeprefix("/private"), tempfile.gettempdir()}, key=len, reverse=True):
        text = text.replace(t.rstrip("/"), "$TMP")
    home = os.path.expanduser("~")
    text = text.replace(home, "~")
    # The agent's own transcript folder names the temp path with dashes.
    text = re.sub(r"-private-var-folders-[A-Za-z0-9_-]+?-T-", "-$TMP-", text)
    return text


# ---------------------------------------------------------------- report


def pct(n, d):
    return f"{100 * n / d:.0f}%" if d else "-"


def summarize(records, label):
    done = [r for r in records if not r.get("skipped")]
    n = len(done)
    first = sum(1 for r in done if r.get("first_try"))
    comp = sum(1 for r in done if r.get("compiles"))
    full = sum(1 for r in done if r.get("passed"))
    gp = sum(r.get("grader_passed", 0) for r in done)
    gt = sum(r.get("grader_total", 0) for r in done)
    turns = [r["agent"]["num_turns"] for r in done if r.get("agent") and r["agent"].get("num_turns")]
    cost = sum((r.get("agent") or {}).get("total_cost_usd") or 0 for r in done)
    wall = [r.get("wall_s", 0) for r in done]
    loops = [r.get("failed_before_pass", 0) for r in done if r.get("observed")]
    codes = {}
    for r in done:
        for c in r.get("first_codes", []):
            codes[c] = codes.get(c, 0) + 1
    lines = [
        f"# Agent evals: {label}",
        "",
        f"{n} tasks run, {len(records) - n} skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.",
        "",
        "| Metric | Result |",
        "|---|---|",
        f"| Compiles on the first attempt | **{pct(first, n)}** ({first}/{n}) |",
        f"| Compiles at the end | {pct(comp, n)} ({comp}/{n}) |",
        f"| Task fully done (compiles, every grader check passes) | **{pct(full, n)}** ({full}/{n}) |",
        f"| Grader checks passed | {pct(gp, gt)} ({gp}/{gt}) |",
        f"| Average fix-loop iterations (failed checks before the first pass) | {sum(loops) / len(loops):.1f} |" if loops else "| Average fix-loop iterations | - |",
        f"| Average turns | {sum(turns) / len(turns):.1f} |" if turns else "| Average turns | - |",
        f"| Average wall time | {sum(wall) / n:.0f} s |" if n else "| Average wall time | - |",
        f"| Total cost | ${cost:.2f} |",
        "",
    ]
    if codes:
        lines += ["Error codes in failed first attempts: " + ", ".join(f"{c} x{k}" for c, k in sorted(codes.items(), key=lambda x: -x[1])), ""]
    lines += ["| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |", "|---|---|---|---|---|---|---|---|---|"]
    for r in records:
        if r.get("skipped"):
            lines.append(f"| {r['task']} | {r['category']} | | | | | | | skipped |")
            continue
        a = r.get("agent") or {}
        note = r.get("error") or ""
        if not note and not r.get("compiles"):
            note = "final: " + " ".join(r.get("final_codes", []))
        elif not note and r.get("first_codes"):
            note = "first: " + " ".join(r["first_codes"])
        if r.get("grader_missing"):
            note += " missing " + ", ".join(r["grader_missing"])
        yes = lambda b: "yes" if b else "no"  # noqa: E731
        lines.append(
            f"| {r['task']} | {r['category']} | {yes(r.get('first_try'))}{'' if r.get('observed', True) else '*'} | {yes(r.get('compiles'))} | "
            f"{r.get('grader_passed', 0)}/{r.get('grader_total', 0)} | {a.get('num_turns') or '-'} | {r.get('wall_s', 0):.0f} s | "
            f"${(a.get('total_cost_usd') or 0):.2f} | {note.strip()} |"
        )
    lines += ["", "`*`: the agent never ran the compiler after editing, so its first attempt is its final answer."]
    return "\n".join(lines) + "\n"


def main():
    p = argparse.ArgumentParser(description="Run the agent eval suite.")
    p.add_argument("--framework", default="twila", choices=sorted(FRAMEWORKS))
    p.add_argument("--model", default="claude-haiku-5-5")
    p.add_argument("--effort", default=None, help="the agent's effort level (low ... max)")
    p.add_argument("--tasks", default="", help="e.g. 01,05-09 (default: all)")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--timeout", type=int, default=1200, help="seconds per task")
    p.add_argument("--budget", type=float, default=3.0, help="most dollars per task")
    p.add_argument("--reference", action="store_true", help="grade the reference answers instead of an agent")
    p.add_argument("--untouched", action="store_true", help="grade the starting project as it is: every task should fail")
    p.add_argument("--twila", default=None, help="the twila to use (default: target/release/twila, else PATH)")
    p.add_argument("--claude", default="claude")
    p.add_argument("--label", default=None, help="name of the results (default: <date>-<model>)")
    p.add_argument("--out", default=os.path.join(EVALS, "results"))
    p.add_argument("--keep", action="store_true", help="keep each temp project")
    p.add_argument("--summarize", default=None, help="only rewrite the report from a raw folder")
    p.add_argument("--regrade", action="store_true", help="grade the apps kept from the run named by --label again, without the agent")
    args = p.parse_args()

    if args.summarize:
        raw = args.summarize.rstrip("/")
        recs = []
        for f in sorted(os.listdir(raw)):
            if f.endswith(".json"):
                with open(os.path.join(raw, f)) as fh:
                    recs.append(json.load(fh))
        label = os.path.basename(raw)
        with open(os.path.join(os.path.dirname(os.path.dirname(raw)), label + ".md"), "w") as fh:
            fh.write(summarize(recs, label))
        return

    if args.twila is None:
        built = os.path.join(ROOT, "target", "release", "twila")
        args.twila = built if os.path.exists(built) else (shutil.which("twila") or "twila")
    args.twila = os.path.abspath(args.twila) if os.sep in args.twila else args.twila
    if args.regrade and not args.label:
        sys.exit("--regrade needs --label, the run to grade again")
    who = "reference" if args.reference else ("untouched" if args.untouched else args.model)
    label = args.label or f"{datetime.date.today().isoformat()}-{who}" + ("" if args.framework == "twila" else f"-{args.framework}")
    out_dir = os.path.join(args.out, "raw", label)
    os.makedirs(out_dir, exist_ok=True)
    ids = pick_tasks(args.tasks)
    if args.regrade:
        ids = [t for t in ids if os.path.isdir(os.path.join(out_dir, t))]
    print(f"{len(ids)} tasks, {args.framework}, {who}, {args.jobs} at a time -> {out_dir}", flush=True)
    records = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as ex:
        futs = {ex.submit(eval_task, args.framework, tid, args, out_dir): tid for tid in ids}
        for f in concurrent.futures.as_completed(futs):
            r = f.result()
            records.append(r)
            state = "skipped" if r.get("skipped") else ("pass" if r.get("passed") else "FAIL")
            extra = r.get("error") or r.get("grader_note", "")[:300].replace("\n", " ")
            print(f"  {r['task']}: {state} first_try={r.get('first_try')} grader={r.get('grader_passed')}/{r.get('grader_total')} {extra}", flush=True)
    records.sort(key=lambda r: r["task"])
    # A partial run (--tasks) adds to what's in the folder already.
    allrecs = {}
    for f in sorted(os.listdir(out_dir)):
        if f.endswith(".json"):
            with open(os.path.join(out_dir, f)) as fh:
                rr = json.load(fh)
                allrecs[rr["task"]] = rr
    report = os.path.join(args.out, label + ".md")
    with open(report, "w") as fh:
        fh.write(summarize([allrecs[k] for k in sorted(allrecs)], label))
    print(f"report: {report}")
    bad = [r for r in records if not r.get("skipped") and not r.get("passed")]
    if args.untouched:
        sys.exit(1 if any(r.get("passed") for r in records) else 0)
    sys.exit(1 if args.reference and bad else 0)


if __name__ == "__main__":
    main()
