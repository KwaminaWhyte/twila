// The Kente extension: starts `kente lsp` for errors, quick fixes,
// completion, hover, go to definition, rename and formatting, and adds
// Run, Test and Check buttons that run the `kente` command in a terminal.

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

// The `kente` command. VS Code opened from the Dock or Finder doesn't see
// the shell's PATH, so after the "kente.path" setting this also looks where
// kente is usually installed, and in the open folder's own build of Kente.
function kente(): string {
  return findKente() ?? setting();
}

function setting(): string {
  return vscode.workspace.getConfiguration("kente").get<string>("path") || "kente";
}

function runnable(file: string): boolean {
  try {
    fs.accessSync(file, fs.constants.X_OK);
    return fs.statSync(file).isFile();
  } catch {
    return false;
  }
}

function findKente(): string | undefined {
  const exe = process.platform === "win32" ? "kente.exe" : "kente";
  const set = setting();
  if (set.includes("/") || set.includes("\\")) {
    return runnable(set) ? set : undefined;
  }
  const home = os.homedir();
  const dirs = [
    ...(process.env.PATH ?? "").split(path.delimiter),
    path.join(home, ".cargo", "bin"),
    path.join(home, ".kente", "bin"),
    "/opt/homebrew/bin",
    "/usr/local/bin",
  ];
  for (const d of dirs) {
    if (d && runnable(path.join(d, set === "kente" ? exe : set))) {
      return path.join(d, set === "kente" ? exe : set);
    }
  }
  // A checkout of Kente itself: its release build, then its debug build.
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
    'Kente: the `kente` command wasn\'t found, so errors, completion and hover are off. Install it (`cargo install --path crates/kente-cli` in the Kente repository) or set "kente.path" to it.',
    "Set kente.path"
  );
  if (pick) {
    await vscode.commands.executeCommand("workbench.action.openSettings", "kente.path");
  }
}

function startClient(context: vscode.ExtensionContext): LanguageClient | undefined {
  const command = findKente();
  if (!command) {
    void notFound();
    return undefined;
  }
  const serverOptions: ServerOptions = {
    run: { command, args: ["lsp"], transport: TransportKind.stdio },
    debug: { command, args: ["lsp"], transport: TransportKind.stdio },
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: "file", language: "kente" }],
    synchronize: {
      // Files the checker reads besides the open ones: other .kn files,
      // kente.toml and kente.lock, fonts and translations.
      fileEvents: vscode.workspace.createFileSystemWatcher(
        "**/{*.kn,kente.toml,kente.lock,stored.lock,*.ttf,*.otf,locales/*.json}"
      ),
    },
  };
  const c = new LanguageClient("kente", "Kente", serverOptions, clientOptions);
  c.start().catch((e) => {
    vscode.window.showErrorMessage(
      `Kente: couldn't start \`${command} lsp\` (${e}). Set "kente.path" to the kente command.`
    );
  });
  context.subscriptions.push(c);
  return c;
}

// The `.kn` file to run: the active editor's, saved first.
async function activeFile(): Promise<vscode.Uri | undefined> {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== "kente") {
    vscode.window.showWarningMessage("Kente: open a .kn file first.");
    return undefined;
  }
  await editor.document.save();
  return editor.document.uri;
}

// The folder of the app a file belongs to: the nearest with a kente.toml,
// else the file's own folder.
async function appFolder(file: vscode.Uri): Promise<string> {
  let dir = path.dirname(file.fsPath);
  for (;;) {
    try {
      await vscode.workspace.fs.stat(vscode.Uri.file(path.join(dir, "kente.toml")));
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

// `kente dev --web app.kn`: the app with edits showing on save. The entry
// is the app's `.kn` file beside its kente.toml if there's one, else the
// open file.
async function run(): Promise<void> {
  const file = await activeFile();
  if (!file) {
    return;
  }
  const dir = await appFolder(file);
  let entry = file.fsPath;
  const entries = await vscode.workspace.findFiles(
    new vscode.RelativePattern(dir, "*.kn")
  );
  for (const e of entries) {
    const text = (await vscode.workspace.fs.readFile(e)).toString();
    if (/^\s*app\s+[A-Za-z_]/m.test(text)) {
      entry = e.fsPath;
      break;
    }
  }
  const target = vscode.workspace.getConfiguration("kente").get<string>("run.target") || "web";
  const t = terminal("Kente: Run", dir);
  t.show();
  t.sendText(`${quote(kente())} dev --${target} ${quote(path.relative(dir, entry) || entry)}`);
}

async function test(): Promise<void> {
  const file = await activeFile();
  if (!file) {
    return;
  }
  const dir = await appFolder(file);
  const t = terminal("Kente: Test", dir);
  t.show();
  t.sendText(`${quote(kente())} test .`);
}

async function check(): Promise<void> {
  const file = await activeFile();
  if (!file) {
    return;
  }
  const dir = await appFolder(file);
  const t = terminal("Kente: Check", dir);
  t.show();
  t.sendText(`${quote(kente())} check .`);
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
    vscode.commands.registerCommand("kente.run", run),
    vscode.commands.registerCommand("kente.test", test),
    vscode.commands.registerCommand("kente.check", check),
    vscode.commands.registerCommand("kente.restartServer", () => restart(context)),
    // A new "kente.path" takes effect at once.
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("kente.path")) {
        void restart(context);
      }
    }),
    // `kente fmt` on save, through the server's formatting.
    vscode.workspace.onWillSaveTextDocument((e) => {
      const on = vscode.workspace.getConfiguration("kente").get<boolean>("formatOnSave");
      if (!on || e.document.languageId !== "kente") {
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
