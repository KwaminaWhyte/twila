// Finding the `twila` command, and the app a file belongs to.

import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import * as vscode from "vscode";

// The `twila` command. VS Code opened from the Dock or Finder doesn't see
// the shell's PATH, so after the "twila.path" setting this also looks where
// twila is usually installed, and in the open folder's own build of Twila.
export function twila(): string {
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

export function findTwila(): string | undefined {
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

// The folder of the app a file belongs to: the nearest with a twila.toml,
// else the file's own folder.
export async function appFolder(file: vscode.Uri): Promise<string> {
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

const APP = /^\s*app\s+[A-Za-z_]/m;

// The file with the `app` in it: `app/app.twl` as `twila new` makes it, else
// one beside twila.toml. The file itself when there's neither.
export async function entryFile(file: vscode.Uri): Promise<string> {
  const dir = await appFolder(file);
  const near = await vscode.workspace.findFiles(new vscode.RelativePattern(dir, "{app/,}*.twl"));
  const first = path.join(dir, "app", "app.twl");
  near.sort((a, b) => Number(b.fsPath === first) - Number(a.fsPath === first));
  const isApp = async (u: vscode.Uri): Promise<boolean> =>
    APP.test(Buffer.from(await vscode.workspace.fs.readFile(u)).toString("utf8"));
  if (await isApp(file)) {
    return file.fsPath;
  }
  for (const u of near) {
    if (await isApp(u)) {
      return u.fsPath;
    }
  }
  return file.fsPath;
}
