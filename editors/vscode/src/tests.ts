// The Testing view: every `test "..."` block, run with `twila test` or
// debugged with `twila dap`.

import { spawn } from "child_process";
import * as path from "path";
import * as vscode from "vscode";
import { appFolder, twila } from "./twila";

// `test "a name"` at the start of a line, as the language has it.
const TEST = /^test\s+"((?:[^"\\]|\\.)*)"/;

function nameOf(item: vscode.TestItem): string {
  return item.label;
}

export function testing(context: vscode.ExtensionContext): vscode.TestController {
  const ctrl = vscode.tests.createTestController("twila", "Twila");
  context.subscriptions.push(ctrl);

  const read = (uri: vscode.Uri, text: string): void => {
    const file = ctrl.createTestItem(
      uri.toString(),
      vscode.workspace.asRelativePath(uri),
      uri
    );
    text.split(/\r?\n/).forEach((line, i) => {
      const m = TEST.exec(line);
      if (m) {
        const name = m[1].replace(/\\(.)/g, "$1");
        const item = ctrl.createTestItem(`${uri.toString()}#${name}`, name, uri);
        item.range = new vscode.Range(i, 0, i, line.length);
        file.children.add(item);
      }
    });
    if (file.children.size > 0) {
      ctrl.items.add(file);
    } else {
      ctrl.items.delete(file.id);
    }
  };
  const load = async (uri: vscode.Uri): Promise<void> => {
    try {
      read(uri, Buffer.from(await vscode.workspace.fs.readFile(uri)).toString("utf8"));
    } catch {
      ctrl.items.delete(uri.toString());
    }
  };
  const all = async (): Promise<void> => {
    const files = await vscode.workspace.findFiles("**/*.twl", "**/{node_modules,target,.twila}/**");
    await Promise.all(files.map(load));
  };
  const opened = (d: vscode.TextDocument): void => {
    if (d.languageId === "twila" && d.uri.scheme === "file") {
      read(d.uri, d.getText());
    }
  };
  ctrl.refreshHandler = all;
  const files = vscode.workspace.createFileSystemWatcher("**/*.twl");
  context.subscriptions.push(
    files,
    files.onDidCreate(load),
    files.onDidChange(load),
    files.onDidDelete((u) => ctrl.items.delete(u.toString())),
    vscode.workspace.onDidOpenTextDocument(opened),
    vscode.workspace.onDidChangeTextDocument((e) => opened(e.document))
  );
  vscode.workspace.textDocuments.forEach(opened);
  void all();

  // What was asked for, by file: a whole file, or some of its tests.
  const wanted = (request: vscode.TestRunRequest): Map<vscode.TestItem, vscode.TestItem[]> => {
    const out = new Map<vscode.TestItem, vscode.TestItem[]>();
    const items = request.include ?? [...ctrl.items].map(([, i]) => i);
    const skip = new Set(request.exclude ?? []);
    for (const item of items) {
      const file = item.parent ?? item;
      const tests = item.parent ? [item] : [...item.children].map(([, i]) => i);
      const list = out.get(file) ?? [];
      list.push(...tests.filter((t) => !skip.has(t) && !list.includes(t)));
      out.set(file, list);
    }
    return out;
  };

  ctrl.createRunProfile(
    "Run",
    vscode.TestRunProfileKind.Run,
    async (request, token) => {
      const run = ctrl.createTestRun(request);
      await vscode.workspace.saveAll(false);
      for (const [file, tests] of wanted(request)) {
        if (token.isCancellationRequested) {
          break;
        }
        // The whole file at once; some of its tests one by one.
        if (tests.length === file.children.size) {
          await runTests(run, token, file, tests);
        } else {
          for (const t of tests) {
            await runTests(run, token, file, [t], nameOf(t));
          }
        }
      }
      run.end();
    },
    true
  );

  ctrl.createRunProfile("Debug", vscode.TestRunProfileKind.Debug, async (request) => {
    for (const [file, tests] of wanted(request)) {
      const whole = tests.length === file.children.size;
      for (const t of whole ? [undefined] : tests) {
        await debugTest(file.uri!, t && nameOf(t));
      }
    }
  });
  return ctrl;
}

/** Debug a file's tests, or the one called `name`. */
export async function debugTest(file: vscode.Uri, name?: string): Promise<boolean> {
  return vscode.debug.startDebugging(vscode.workspace.getWorkspaceFolder(file), {
    type: "twila",
    request: "launch",
    name: name ? `Test: ${name}` : `Tests in ${path.basename(file.fsPath)}`,
    program: file.fsPath,
    mode: "test",
    filter: name,
    cwd: await appFolder(file),
  });
}

/** One `twila test`, its ✓, ✗ and ○ lines read back to the tests. */
async function runTests(
  run: vscode.TestRun,
  token: vscode.CancellationToken,
  file: vscode.TestItem,
  tests: vscode.TestItem[],
  filter?: string
): Promise<void> {
  tests.forEach((t) => run.started(t));
  const args = ["test", file.uri!.fsPath, ...(filter ? ["--filter", filter] : [])];
  const cwd = await appFolder(file.uri!);
  const out = await new Promise<string>((done) => {
    let text = "";
    const p = spawn(twila(), args, { cwd, env: { ...process.env, NO_COLOR: "1" } });
    const stop = token.onCancellationRequested(() => p.kill());
    const hear = (d: string): void => {
      text += d;
      run.appendOutput(d.replace(/\r?\n/g, "\r\n"));
    };
    p.stdout.setEncoding("utf8").on("data", hear);
    p.stderr.setEncoding("utf8").on("data", hear);
    p.on("error", (e) => hear(`can't run \`${twila()} test\`: ${e.message}\n`));
    p.on("close", () => {
      stop.dispose();
      done(text);
    });
  });
  const results = parse(out);
  for (const t of tests) {
    const r = results.get(nameOf(t));
    if (!r) {
      // It didn't get to run: the file doesn't check, or it was stopped.
      if (token.isCancellationRequested) {
        run.skipped(t);
      } else {
        run.errored(t, new vscode.TestMessage(out.trim() || "the test didn't run"));
      }
    } else if (r.kind === "passed") {
      run.passed(t, r.ms);
    } else if (r.kind === "skipped") {
      run.skipped(t);
    } else {
      const m = new vscode.TestMessage(r.why.trim());
      const at = lineIn(r.why, path.basename(file.uri!.fsPath)) ?? t.range?.start.line;
      if (at !== undefined) {
        m.location = new vscode.Location(file.uri!, new vscode.Position(at, 0));
      }
      run.failed(t, m);
    }
  }
}

export interface Result {
  kind: "passed" | "failed" | "skipped";
  ms?: number;
  why: string;
}

/** What `twila test` printed, by the test's name. */
export function parse(out: string): Map<string, Result> {
  const all = new Map<string, Result>();
  let last: Result | undefined;
  for (const line of out.split(/\r?\n/)) {
    const m = /^\s+([✓✗○]) (.*)$/.exec(line);
    if (m) {
      const ms = /^(.*) \((\d+) ms\)$/.exec(m[2]);
      const skip = /^(.*) \((skipped: .*)\)$/.exec(m[2]);
      if (m[1] === "✓") {
        last = { kind: "passed", ms: ms ? Number(ms[2]) : undefined, why: "" };
        all.set(ms ? ms[1] : m[2], last);
      } else if (m[1] === "○") {
        last = { kind: "skipped", why: skip ? skip[2] : "" };
        all.set(skip ? skip[1] : m[2], last);
      } else {
        last = { kind: "failed", why: "" };
        all.set(m[2], last);
      }
    } else if (/^\S/.test(line)) {
      last = undefined;
    } else if (last?.kind === "failed") {
      last.why += line.replace(/^ {4}/, "") + "\n";
    }
  }
  return all;
}

/** The line a failure names in `file` (`app.twl:24`), from 0. */
function lineIn(why: string, file: string): number | undefined {
  const at = why.lastIndexOf(`${file}:`);
  const n = at < 0 ? NaN : parseInt(why.slice(at + file.length + 1), 10);
  return n > 0 ? n - 1 : undefined;
}
