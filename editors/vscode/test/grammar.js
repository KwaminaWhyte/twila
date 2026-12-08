// Loads the grammar the way VS Code does (vscode-textmate with Oniguruma)
// and tokenizes every examples/**/*.twl: each file must end where it began
// (no string or block left open), and known spots must get their scopes.

const fs = require("fs");
const path = require("path");
const vsctm = require("vscode-textmate");
const oniguruma = require("vscode-oniguruma");

const root = path.join(__dirname, "..", "..", "..");
const wasm = fs.readFileSync(
  path.join(path.dirname(require.resolve("vscode-oniguruma")), "onig.wasm")
);

const registry = new vsctm.Registry({
  onigLib: oniguruma.loadWASM(wasm.buffer).then(() => ({
    createOnigScanner: (p) => new oniguruma.OnigScanner(p),
    createOnigString: (s) => new oniguruma.OnigString(s),
  })),
  loadGrammar: async (scope) => {
    if (scope !== "source.twila") {
      return null;
    }
    const file = path.join(__dirname, "..", "syntaxes", "twila.tmLanguage.json");
    return vsctm.parseRawGrammar(fs.readFileSync(file, "utf8"), file);
  },
});

function files(dir, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory() && !e.name.startsWith(".") && e.name !== "target") {
      files(p, out);
    } else if (e.name.endsWith(".twl")) {
      out.push(p);
    }
  }
  return out;
}

function tokenize(grammar, text) {
  let stack = vsctm.INITIAL;
  const out = [];
  for (const line of text.split("\n")) {
    const r = grammar.tokenizeLine(line, stack);
    for (const t of r.tokens) {
      out.push({ text: line.slice(t.startIndex, t.endIndex), scopes: t.scopes });
    }
    stack = r.ruleStack;
  }
  return { tokens: out, depth: stack.depth };
}

function expect(tokens, text, scope) {
  const all = tokens.filter((t) => t.text === text);
  if (!all.some((t) => t.scopes.some((s) => s.startsWith(scope)))) {
    const got = all.map((t) => t.scopes.join(" ")).join(" | ") || "nothing";
    throw new Error(`\`${text}\` should be ${scope}, got ${got}`);
  }
}

(async () => {
  const grammar = await registry.loadGrammar("source.twila");
  const all = files(path.join(root, "examples")).concat([
    path.join(root, "crates", "twila-types", "std", "core.twl"),
  ]);
  let n = 0;
  for (const f of all) {
    const { depth } = tokenize(grammar, fs.readFileSync(f, "utf8"));
    if (depth !== 1) {
      throw new Error(`${path.relative(root, f)}: something is left open at the end (depth ${depth})`);
    }
    n++;
  }

  const sample = [
    "// A counter.",
    "app Counter {",
    "  state count = 0",
    "  view {",
    "    Text(\"{count} taps, {items.count { it.done }} done \\{literal\\}\", style: .muted)",
    "    Button(\"Add\") { count += 1 }",
    "  }",
    "}",
  ].join("\n");
  const { tokens } = tokenize(grammar, sample);
  expect(tokens, "// A counter.", "comment.line");
  expect(tokens, "app", "storage.type");
  expect(tokens, "Counter", "entity.name.type");
  expect(tokens, "state", "storage.type");
  expect(tokens, "count", "variable.other.declaration");
  expect(tokens, " taps, ", "string.quoted.double");
  expect(tokens, "{", "punctuation.section.interpolation.begin");
  expect(tokens, " done ", "string.quoted.double");
  expect(tokens, "it", "variable.language");
  expect(tokens, "\\{", "constant.character.escape");
  expect(tokens, "muted", "variable.other.enummember");
  expect(tokens, "Button", "entity.name.type");
  expect(tokens, "style", "variable.parameter");
  console.log(`grammar ok: ${n} files tokenized, scopes as expected`);
})().catch((e) => {
  console.error(e.message || e);
  process.exit(1);
});
