// The debugger: `twila dap`, started by VS Code for a "twila" configuration.

import * as path from "path";
import * as vscode from "vscode";
import { appFolder, entryFile, findTwila, twila } from "./twila";

export function debugging(context: vscode.ExtensionContext): void {
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterDescriptorFactory("twila", {
      createDebugAdapterDescriptor(): vscode.DebugAdapterDescriptor {
        if (!findTwila()) {
          throw new Error('the `twila` command wasn\'t found: set "twila.path" to it');
        }
        return new vscode.DebugAdapterExecutable(twila(), ["dap"]);
      },
    }),
    // The browser opens when the preview says where it is.
    vscode.debug.registerDebugAdapterTrackerFactory("twila", {
      createDebugAdapterTracker: () => ({
        onDidSendMessage(m: { event?: string; body?: { output?: string } }): void {
          const at = m.event === "output" ? preview(m.body?.output ?? "") : undefined;
          if (at) {
            void vscode.env.openExternal(vscode.Uri.parse(at));
          }
        },
      }),
    }),
    vscode.debug.registerDebugConfigurationProvider("twila", {
      resolveDebugConfiguration: (_, config) => resolve(config),
      resolveDebugConfigurationWithSubstitutedVariables: (_, config) => complete(config),
    }),
    vscode.commands.registerCommand("twila.debug", async () => {
      const config = await resolve({ type: "", request: "", name: "" });
      if (config) {
        const file = vscode.Uri.file(config.program);
        await vscode.debug.startDebugging(vscode.workspace.getWorkspaceFolder(file), config);
      }
    })
  );
}

// F5 with no launch.json: the tests of a file that has some, else the app.
async function resolve(
  config: vscode.DebugConfiguration
): Promise<vscode.DebugConfiguration | undefined> {
  if (config.type || config.request || config.name) {
    return config;
  }
  const doc = vscode.window.activeTextEditor?.document;
  if (doc?.languageId !== "twila") {
    void vscode.window.showWarningMessage("Twila: open a .twl file first.");
    return undefined;
  }
  const tests = /^test\s+"/m.test(doc.getText());
  return {
    type: "twila",
    request: "launch",
    name: tests ? `Tests in ${path.basename(doc.fileName)}` : "App in the browser",
    program: tests ? doc.fileName : await entryFile(doc.uri),
    mode: tests ? "test" : "web",
  };
}

// With `${file}` filled in: the app's own file for the browser, and its
// folder to run in.
async function complete(config: vscode.DebugConfiguration): Promise<vscode.DebugConfiguration> {
  await vscode.workspace.saveAll(false);
  if (config.program) {
    const file = vscode.Uri.file(config.program);
    config.cwd ??= await appFolder(file);
    if (config.mode === "web") {
      config.program = await entryFile(file);
    }
  }
  return config;
}

/** The address `twila dev --web` said it's at, in the debug console. */
export function preview(output: string): string | undefined {
  return /Previewing .* at (http:\/\/localhost:\d+)/.exec(output)?.[1];
}
