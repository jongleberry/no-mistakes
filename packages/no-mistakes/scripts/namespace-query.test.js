const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test("a qualified typeof reads only the named namespace member", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(
    __dirname,
    "../../../test-cases/codebase-analysis/tests-impact-symbol/fixture/warbler",
  );
  for (const symbol of ["Wren", "Finch"]) {
    const report = await api.symbols({
      root,
      files: ["nest.ts"],
      mode: "signature-impact",
      symbol,
    });
    const expected = ["index.ts", "pass.ts", "spread.ts", "whole.ts"];
    if (symbol === "Finch") expected.push("read.ts", "target.ts");
    assert.deepEqual(report.productionCallers.map((entry) => entry.file).sort(), expected.sort());
    assert.ok(
      report.exports.some((entry) => entry.file === "barrel.ts" && entry.symbol === "Flock"),
    );
  }
});
