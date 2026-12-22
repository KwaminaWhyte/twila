// Run inside VS Code by editor.js.
const assert = require("assert");
const fs = require("fs");
const path = require("path");
const vscode = require("vscode");

const until = async (what, get, ms = 20000) => {
  for (const end = Date.now() + ms; Date.now() < end; ) {
    const v = await get();
    if (v) {
      return v;
    }
    await new Promise((r) => setTimeout(r, 50));
  }
  throw new Error(`${what} didn't happen`);
};

async function checks(say) {
  const file = vscode.Uri.file(
    path.join(vscode.workspace.workspaceFolders[0].uri.fsPath, "app/app.twl")
  );
  const doc = await vscode.workspace.openTextDocument(file);
  await vscode.window.showTextDocument(doc);
  const line = (text) => doc.getText().split("\n").findIndex((l) => l.includes(text));
  const at = new vscode.Position(line("sum += "), 5);
  await until("hover", async () => {
    const h = await vscode.commands.executeCommand("vscode.executeHoverProvider", file, at);
    return h?.length;
  });
  say("language server ok");

  const stops = [];
  const said = [];
  const waiting = [];
  vscode.debug.registerDebugAdapterTrackerFactory("twila", {
    createDebugAdapterTracker: () => ({
      onDidSendMessage(m) {
        if (m.event === "stopped") {
          stops.push(m.body);
        } else if (m.event === "output") {
          said.push(m.body.output);
        } else if (m.event === "terminated") {
          waiting.push("ended");
        }
      },
    }),
  });
  vscode.debug.addBreakpoints([
    new vscode.SourceBreakpoint(
      new vscode.Location(file, new vscode.Position(line("sum += "), 0))
    ),
  ]);
  await vscode.commands.executeCommand("twila.debug");
  await until("the breakpoint", () => stops.length);
  const s = vscode.debug.activeDebugSession;
  const { stackFrames } = await s.customRequest("stackTrace", { threadId: 1 });
  assert.strictEqual(stackFrames[0].line, line("sum += ") + 1);
  assert.strictEqual(stackFrames[0].source.path, file.fsPath);
  const v = await s.customRequest("evaluate", { expression: "i.name", frameId: 1 });
  assert.strictEqual(v.result, '"a"');
  vscode.debug.removeBreakpoints(vscode.debug.breakpoints);
  await s.customRequest("setExceptionBreakpoints", { filters: [] });
  await s.customRequest("continue", { threadId: 1 });
  await until("the end", () => waiting.length);
  assert.match(said.join(""), /1 failed, 2 passed/);
  say("debugger ok");

  // Every test in the file, from the Testing view.
  await vscode.commands.executeCommand("testing.runCurrentFile");
  say("tests ran");
  await new Promise((r) => setTimeout(r, Number(process.env.TWILA_LOOK || 0)));
}

exports.run = async () => {
  let text = "";
  const say = (t) => {
    text += t;
    fs.writeFileSync(process.env.TWILA_RESULT, text);
  };
  try {
    await checks((t) => say(t + "\n"));
    say("editor ok");
  } catch (e) {
    say(`${e.stack}\n`);
    throw e;
  }
};
