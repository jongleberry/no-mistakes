const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const test = globalThis.test || require("node:test").test;
const { LOCK_FREE_METHODS, installNativeApiLockTrace } = require("./native-api-lock-trace.js");

function snakeToCamel(name) {
  return name.replace(/_([a-z])/g, (_, ch) => ch.toUpperCase());
}

function collectRsFiles(dir) {
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...collectRsFiles(full));
    else if (entry.name.endsWith(".rs")) out.push(full);
  }
  return out;
}

test("LOCK_FREE_METHODS matches pure, independent, and primitive N-API bindings", () => {
  const napiSrc = path.join(__dirname, "../../crates/no-mistakes-napi/src");
  const derived = new Set();
  const macroRe =
    /json_binding!\s*\(\s*\w+\s*,\s*"([^"]+)"\s*,[^)]*,\s*(pure|independent)\s*,?\s*\)/g;
  for (const file of collectRsFiles(napiSrc)) {
    if (file.endsWith("binding_macro.rs")) continue;
    const text = fs.readFileSync(file, "utf8");
    for (const match of text.matchAll(macroRe)) {
      derived.add(match[1]);
    }
  }
  const primitives = fs.readFileSync(path.join(napiSrc, "primitive_bindings.rs"), "utf8");
  for (const match of primitives.matchAll(/#\[cfg_attr\(not\(test\),\s*napi\)\]\s*pub fn (\w+)/g)) {
    derived.add(snakeToCamel(match[1]));
  }
  assert.deepEqual([...LOCK_FREE_METHODS].sort(), [...derived].sort());
});

test("lock trace excludes lock-free pure and primitive N-API methods", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-lock-trace-"));
  const addonPath =
    require.resolve("../../fixtures/ci/native-api-tests/runner/lock-free-addon.cjs");
  const logPath = path.join(dir, "events.jsonl");
  delete require.cache[addonPath];
  try {
    assert.equal(installNativeApiLockTrace({ addonPath, logPath }), true);
    const fakeAddon = require("../../fixtures/ci/native-api-tests/runner/lock-free-addon.cjs");
    fakeAddon.parsePostgresSqlJson(Buffer.from("{}"));
    fakeAddon.postgresTableInventoryJson(Buffer.from("[]"));
    fakeAddon.extractExecutedPostgresSqlJson(Buffer.from("{}"));
    fakeAddon.postgresIdempotentInsertJson(Buffer.from("{}"));
    fakeAddon.postgresRequireMatchesJson(Buffer.from("{}"));
    fakeAddon.lockStatusJson(Buffer.from("{}"));
    assert.equal(fs.existsSync(logPath), false);
    fakeAddon.checkJson(Buffer.from("{}"));
    const lines = fs.readFileSync(logPath, "utf8").trim().split("\n");
    assert.equal(lines.length, 1);
    assert.equal(JSON.parse(lines[0]).request, "checkJson");
  } finally {
    delete require.cache[addonPath];
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
