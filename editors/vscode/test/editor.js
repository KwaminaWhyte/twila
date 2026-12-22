// The extension in a real VS Code, with its own settings and extensions
// folders: `npm run test:editor`. CODE is the VS Code to use, TWILA the
// `twila` command.
const { spawnSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const code =
  process.env.CODE || "/Applications/Visual Studio Code.app/Contents/MacOS/Code";
const root = path.join(__dirname, "..");
const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "twila-vsc-")));
const work = path.join(dir, "work");
const result = path.join(dir, "result");
fs.mkdirSync(path.join(work, "app"), { recursive: true });
fs.writeFileSync(path.join(work, "twila.toml"), '[app]\nname = "Shop"\nid = "dev.twila.shop"\n');
fs.copyFileSync(
  path.join(root, "../../crates/twila-cli/tests/dap/shop.twl"),
  path.join(work, "app/app.twl")
);
fs.mkdirSync(path.join(dir, "data/User"), { recursive: true });
fs.writeFileSync(
  path.join(dir, "data/User/settings.json"),
  JSON.stringify({
    "twila.path": process.env.TWILA || "twila",
    "telemetry.telemetryLevel": "off",
    "update.mode": "none",
    "security.workspace.trust.enabled": false,
  })
);
const env = { ...process.env, TWILA_RESULT: result };
delete env.ELECTRON_RUN_AS_NODE;
const r = spawnSync(
  code,
  [
    work,
    `--extensionDevelopmentPath=${root}`,
    `--extensionTestsPath=${path.join(__dirname, "inside.js")}`,
    `--user-data-dir=${path.join(dir, "data")}`,
    `--extensions-dir=${path.join(dir, "ext")}`,
    "--disable-extensions",
    "--skip-welcome",
    "--skip-release-notes",
  ],
  { env, timeout: 90000, encoding: "utf8" }
);
const said = fs.existsSync(result) ? fs.readFileSync(result, "utf8") : "";
console.log(said || r.stderr);
fs.rmSync(dir, { recursive: true, force: true });
process.exit(said.endsWith("editor ok") ? 0 : 1);
