#!/usr/bin/env python3
"""The budgets in docs/06 §2 that a computer with no phone can check. Exits 1
when one is over. CI runs it on every push; run it here before a release:

    cargo build --release -p twila-cli && scripts/budgets.py [--apk]

--apk also builds the hello-world release APK (needs the Android SDK and NDK,
about two minutes). Don't raise a limit without an ADR (AGENTS.md rule 4).
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHECK_LINES = 10_000
CHECK_MS = 300
APK_MB = 4.0

HELLO = 'app Hello {\n  start Home()\n}\n\nscreen Home {\n  view {\n    Text("Hello, world")\n  }\n}\n'

# One screen of an ordinary app: a type, state, a function, a list, a test.
SCREEN = """use "../model" {{ Item }}

pub screen Page{n} {{
  state items: List<Item> = []
  state draft = ""
  derived left = items.count {{ !it.done }}

  fn add() {{
    if draft.trim() == "" {{
      return
    }}
    items.append(Item(title: draft))
    draft = ""
  }}

  view {{
    Screen(title: "Page {n}") {{
      Column(gap: 12, padding: 16) {{
        Text("{{left}} left of {{items.count}}", style: .headline)
        Row(gap: 8) {{
          TextField("New item", text: $draft)
          Button("Add") {{ add() }}
        }}
        List(items) {{ item in
          Text(item.title, color: if item.done {{ .muted }} else {{ .text }})
        }}
      }}
    }}
  }}
}}

test "page {n} adds an item" {{
  let page = launch(Page{n}())
  page.enter("Bread", into: "New item")
  page.tap("Add")
  expect(page.sees("1 left of 1"))
}}
"""


def project(folder):
    """An app of about CHECK_LINES lines, a screen in each file."""
    os.makedirs(os.path.join(folder, "app", "screens"))
    write = lambda p, t: open(os.path.join(folder, p), "w").write(t)
    write("twila.toml", '[app]\nname = "Big"\nid = "dev.twila.big"\n')
    write(
        "app/model.twl",
        "pub type Item {\n  id: Id = Id.new()\n  title: String\n  done: Bool = false\n}\n",
    )
    count = CHECK_LINES // SCREEN.count("\n") + 1
    uses = "".join(f'use "./screens/page{n}" {{ Page{n} }}\n' for n in range(count))
    links = "".join(f'      Button("Page {n}") {{ go Page{n}() }}\n' for n in range(count))
    write(
        "app/app.twl",
        f"{uses}\napp Big {{\n  start Home()\n}}\n\nscreen Home {{\n  view {{\n"
        f"    Scroll {{\n{links}    }}\n  }}\n}}\n",
    )
    for n in range(count):
        write(f"app/screens/page{n}.twl", SCREEN.format(n=n))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--apk", action="store_true")
    ap.add_argument("--twila", default=os.path.join(ROOT, "target", "release", "twila"))
    args = ap.parse_args()
    twila = os.path.abspath(args.twila)
    over = []

    def budget(what, got, limit, unit):
        ok = got <= limit
        print(f"{'ok  ' if ok else 'OVER'}  {what}: {got:.2f} {unit} (budget {limit} {unit})", flush=True)
        if not ok:
            over.append(what)

    work = tempfile.mkdtemp(prefix="twila-budgets-")
    try:
        big = os.path.join(work, "big")
        project(big)
        times = []
        for _ in range(7):
            start = time.perf_counter()
            r = subprocess.run([twila, "check"], cwd=big, capture_output=True, text=True)
            times.append((time.perf_counter() - start) * 1000)
            if r.returncode:
                sys.exit(f"the sample app doesn't check:\n{(r.stdout + r.stderr)[:2000]}")
        # The middle one: the first also reads the binary from disk.
        budget("twila check, 10,000 lines", sorted(times)[len(times) // 2], CHECK_MS, "ms")

        # Says its own budget (docs/06), and fails over it.
        r = subprocess.run([twila, "lsp", "--bench"], cwd=work, capture_output=True, text=True)
        print(("ok  " if r.returncode == 0 else "OVER") + "  editor: " + r.stdout.strip().splitlines()[-1])
        if r.returncode:
            over.append("editor")

        if args.apk:
            hello = os.path.join(work, "hello")
            os.makedirs(hello)
            with open(os.path.join(hello, "hello.twl"), "w") as f:
                f.write(HELLO)
            r = subprocess.run([twila, "build", "android", "hello.twl"], cwd=hello, capture_output=True, text=True)
            m = re.search(r"arm64-v8a-release\.apk\s+([\d.]+) MB", r.stdout)
            if r.returncode or not m:
                sys.exit(f"the hello app doesn't build:\n{(r.stdout + r.stderr)[-3000:]}")
            print(r.stdout[r.stdout.find("Size report") :].split("Install on")[0].rstrip())
            budget("hello-world APK, arm64", float(m.group(1)), APK_MB, "MB")
    finally:
        shutil.rmtree(work, ignore_errors=True)
    if over:
        sys.exit("over budget: " + ", ".join(over))


if __name__ == "__main__":
    main()
