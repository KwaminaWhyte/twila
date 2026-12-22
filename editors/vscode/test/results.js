// Reading `twila test`'s output, with the parts of VS Code it doesn't use
// left out.
const assert = require("assert");
const Module = require("module");
const load = Module._load;
Module._load = (name, ...rest) => (name === "vscode" ? {} : load(name, ...rest));
const { parse } = require("../out/tests.js");
const { preview } = require("../out/debug.js");

const all = parse(`/app/shop.twl
  ✓ adds (up) (0 ms)
  ○ on a phone (skipped: \`resize\` needs a computer)
  ✗ breaks
    the app crashed: index 7 is outside the list
    in half (app.twl:24)
✗ 1 failed, 1 passed, 1 skipped
`);
assert.deepStrictEqual(all.get("adds (up)"), { kind: "passed", ms: 0, why: "" });
assert.strictEqual(all.get("on a phone").kind, "skipped");
assert.strictEqual(
  all.get("breaks").why,
  "the app crashed: index 7 is outside the list\nin half (app.twl:24)\n"
);
assert.strictEqual(all.size, 3);
assert.strictEqual(
  preview("Previewing app.twl at http://localhost:7701\n"),
  "http://localhost:7701"
);
console.log("results ok");
