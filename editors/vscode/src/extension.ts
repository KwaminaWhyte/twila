// The Twila extension: starts `twila lsp` for errors, quick fixes,
// completion, hover, go to definition, rename and formatting, and adds
// Run, Test and Check buttons that run the `twila` command in a terminal.

import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import * as vscode from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
  TransportKind,
} from "vscode-languageclient/node";

let client: LanguageClient | undefined;

// The `twila` command. VS Code opened from the Dock or Finder doesn't see
// the shell's PATH, so after the "twila.path" setting this also looks where
// twila is usually installed, and in the open folder's own build of Twila.
function twila(): string {
  return findTwila() ?? setting();
}

function setting(): string {
  return vscode.workspace.getConfiguration("twila").get<string>("path") || "twila";
}

function runnable(file: string): boolean {
  try {
    fs.accessSync(file, fs.constants.X_OK);
    return fs.statSync(file).isFile();
  } catch {
    return false;
  }
}

function findTwila(): string | undefined {
  const exe = process.platform === "win32" ? "twila.exe" : "twila";
  const set = setting();
  if (set.includes("/") || set.includes("\\")) {
    return runnable(set) ? set : undefined;
  }
  const home = os.homedir();
  const dirs = [
    ...(process.env.PATH ?? "").split(path.delimiter),
    path.join(home, ".cargo", "bin"),
    path.join(home, ".twila", "bin"),
    "/opt/homebrew/bin",
    "/usr/local/bin",
  ];
  for (const d of dirs) {
    if (d && runnable(path.join(d, set === "twila" ? exe : set))) {
      return path.join(d, set === "twila" ? exe : set);
    }
  }
  // A checkout of Twila itself: its release build, then its debug build.
  for (const folder of vscode.workspace.workspaceFolders ?? []) {
    let dir = folder.uri.fsPath;
    for (;;) {
      for (const build of ["release", "debug"]) {
        const f = path.join(dir, "target", build, exe);
        if (runnable(f)) {
          return f;
        }
      }
      const up = path.dirname(dir);
      if (up === dir) {
        break;
      }
      dir = up;
    }
  }
  return undefined;
}

async function notFound(): Promise<void> {
  const pick = await vscode.window.showErrorMessage(
    'Twila: the `twila` command wasn\'t found, so errors, completion and hover are off. Install it (`cargo install --path crates/twila-cli` in the Twila repository) or set "twila.path" to it.',
    "Set twila.path"
  );
  if (pick) {
    await vscode.commands.executeCommand("workbench.action.openSettings", "twila.path");
  }
}

function startClient(context: vscode.ExtensionContext): LanguageClient | undefined {
  const command = findTwila();
  if (!command) {
    void notFound();
    return undefined;
  }
  const serverOptions: ServerOptions = {
    run: { command, args: ["lsp"], transport: TransportKind.stdio },
    debug: { command, args: ["lsp"], transport: TransportKind.stdio },
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: "file", language: "twila" }],
    synchronize: {
      // Files the checker reads besides the open ones: other .twl files,
      // twila.toml and twila.lock, fonts and translations.
      fileEvents: vscode.workspace.createFileSystemWatcher(
        "**/{*.twl,twila.toml,twila.lock,stored.lock,*.ttf,*.otf,locales/*.json}"
      ),
    },
  };
  const c = new LanguageClient("twila", "Twila", serverOptions, clientOptions);
  c.start().catch((e) => {
    vscode.window.showErrorMessage(
      `Twila: couldn't start \`${command} lsp\` (${e}). Set "twila.path" to the twila command.`
    );
  });
  context.subscriptions.push(c);
  return c;
}

// The `.twl` file to run: the active editor's, saved first.
async function activeFile(): Promise<vscode.Uri | undefined> {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== "twila") {
    vscode.window.showWarningMessage("Twila: open a .twl file first.");
    return undefined;
  }
  await editor.document.save();
  return editor.document.uri;
}

// The folder of the app a file belongs to: the nearest with a twila.toml,
// else the file's own folder.
async function appFolder(file: vscode.Uri): Promise<string> {
  let dir = path.dirname(file.fsPath);
  for (;;) {
    try {
      await vscode.workspace.fs.stat(vscode.Uri.file(path.join(dir, "twila.toml")));
      return dir;
    } catch {
      const up = path.dirname(dir);
      if (up === dir) {
        return path.dirname(file.fsPath);
      }
      dir = up;
    }
  }
}

function quote(s: string): string {
  return /^[A-Za-z0-9_./:-]+$/.test(s) ? s : `'${s.replace(/'/g, "'\\''")}'`;
}

function terminal(name: string, cwd: string): vscode.Terminal {
  const old = vscode.window.terminals.find((t) => t.name === name);
  if (old) {
    old.dispose();
  }
  return vscode.window.createTerminal({ name, cwd });
}

// `twila dev --web app.twl`: the app with edits showing on save. The entry
// is the app's `.twl` file beside its twila.toml if there's one, else the
// open file.
async function run(): Promise<void> {
  const file = await activeFile();
  if (!file) {
    return;
  }
  const dir = await appFolder(file);
  let entry = file.fsPath;
  const entries = await vscode.workspace.findFiles(
    new vscode.RelativePattern(dir, "*.twl")
  );
  for (const e of entries) {
    const text = (await vscode.workspace.fs.readFile(e)).toString();
    if (/^\s*app\s+[A-Za-z_]/m.test(text)) {
      entry = e.fsPath;
      break;
    }
  }
  const target = vscode.workspace.getConfiguration("twila").get<string>("run.target") || "web";
  const t = terminal("Twila: Run", dir);
  t.show();
  t.sendText(`${quote(twila())} dev --${target} ${quote(path.relative(dir, entry) || entry)}`);
}

async function test(): Promise<void> {
  const file = await activeFile();
  if (!file) {
    return;
  }
  const dir = await appFolder(file);
  const t = terminal("Twila: Test", dir);
  t.show();
  t.sendText(`${quote(twila())} test .`);
}

async function check(): Promise<void> {
  const file = await activeFile();
  if (!file) {
    return;
  }
  const dir = await appFolder(file);
  const t = terminal("Twila: Check", dir);
  t.show();
  t.sendText(`${quote(twila())} check .`);
}

async function restart(context: vscode.ExtensionContext): Promise<void> {
  if (client) {
    await client.stop();
  }
  client = startClient(context);
}

export function activate(context: vscode.ExtensionContext): void {
  client = startClient(context);
  context.subscriptions.push(
    vscode.commands.registerCommand("twila.run", run),
    vscode.commands.registerCommand("twila.test", test),
    vscode.commands.registerCommand("twila.check", check),
    vscode.commands.registerCommand("twila.restartServer", () => restart(context)),
    // A new "twila.path" takes effect at once.
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("twila.path")) {
        void restart(context);
      }
    }),
    // `twila fmt` on save, through the server's formatting.
    vscode.workspace.onWillSaveTextDocument((e) => {
      const on = vscode.workspace.getConfiguration("twila").get<boolean>("formatOnSave");
      if (!on || e.document.languageId !== "twila") {
        return;
      }
      e.waitUntil(
        vscode.commands.executeCommand<vscode.TextEdit[]>(
          "vscode.executeFormatDocumentProvider",
          e.document.uri,
          { tabSize: 2, insertSpaces: true }
        ).then((edits) => edits ?? [])
      );
    })
  );
}

export function deactivate(): Thenable<void> | undefined {
  return client?.stop();
}
