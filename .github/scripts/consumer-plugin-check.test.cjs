const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { readFileSync, mkdtempSync } = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const { detect, normalize, compare, render } = require("./consumer-plugin-check.cjs");

const fixtures = path.join(__dirname, "fixtures/consumer-plugin-check");
const script = path.join(__dirname, "consumer-plugin-check.cjs");
const json = (name) => JSON.parse(readFileSync(path.join(fixtures, name), "utf8"));

test("detect finds the linter and config that load the plugin", () => {
  assert.deepEqual(detect(path.join(fixtures, "oxlint-app")), {
    linter: "oxlint", config: ".oxlintrc.json", packageManager: "pnpm", notice: "",
  });
  assert.deepEqual(detect(path.join(fixtures, "eslint-app")), {
    linter: "eslint", config: "eslint.config.mjs", packageManager: "npm", notice: "",
  });
  assert.equal(detect(path.join(fixtures, "both-app")).linter, "oxlint");
});

test("detect skips a consumer with no plugin config or no lockfile", () => {
  const noPlugin = detect(path.join(fixtures, "no-plugin-app"));
  assert.equal(noPlugin.linter, "none");
  assert.match(noPlugin.notice, /loads eslint-plugin-no-mistakes/);
  const noLock = detect(path.join(fixtures, "no-lock-app"));
  assert.equal(noLock.linter, "none");
  assert.match(noLock.notice, /lockfile/);
});

test("normalize keeps only no-mistakes diagnostics from oxlint output", () => {
  assert.deepEqual(normalize("oxlint", json("oxlint-raw.json"), ""), [
    { rule: "example-rule", file: "src/a.ts", line: 4, message: "Example rule message." },
    { rule: "other-rule", file: "src/b.ts", line: 9, message: "Other rule." },
  ]);
});

test("normalize keeps only no-mistakes diagnostics from ESLint output and relativizes paths", () => {
  assert.deepEqual(normalize("eslint", json("eslint-raw.json"), "/work/consumer"), json("eslint-expected.json"));
});

test("compare reports candidate-only diagnostics as added and baseline-only as fixed", () => {
  const { added, fixed } = compare(json("baseline.json"), json("candidate.json"));
  assert.deepEqual(added.map((item) => `${item.rule} ${item.file}:${item.line}`), [
    "new-rule src/d.ts:7",
    "other-rule src/b.ts:9",
  ]);
  assert.deepEqual(fixed.map((item) => `${item.rule} ${item.file}:${item.line}`), ["example-rule src/c.ts:2"]);
});

test("compare passes when the candidate only matches or fixes the baseline", () => {
  const baseline = json("baseline.json");
  assert.deepEqual(compare(baseline, baseline), { added: [], fixed: [] });
  assert.equal(compare(baseline, []).added.length, 0);
});

test("render prints each new diagnostic and fixed ones as information", () => {
  const text = render(compare(json("baseline.json"), json("candidate.json")));
  assert.match(text, /^new: new-rule {2}src\/d\.ts:7 {2}New rule message\.$/m);
  assert.match(text, /^fixed: example-rule {2}src\/c\.ts:2 {2}Fixed later\.$/m);
  assert.match(text, /2 new, 1 fixed/);
});

test("compare exits 1 on new diagnostics, 0 otherwise, and 2 on malformed input", () => {
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
  const f = (name) => path.join(fixtures, name);
  assert.equal(run("compare", f("baseline.json"), f("candidate.json")).status, 1);
  assert.equal(run("compare", f("baseline.json"), f("baseline.json")).status, 0);
  assert.equal(run("compare", f("malformed.json"), f("baseline.json")).status, 2);
});

test("normalize command writes the filtered file", () => {
  const out = path.join(mkdtempSync(path.join(os.tmpdir(), "cpc-")), "out.json");
  const result = spawnSync(process.execPath, [script, "normalize", "oxlint", path.join(fixtures, "oxlint-raw.json"), out], { encoding: "utf8" });
  assert.equal(result.status, 0);
  assert.equal(JSON.parse(readFileSync(out, "utf8")).length, 2);
});
