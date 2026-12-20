const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test("check preserves imports when value flow is excluded", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = join(
    __dirname,
    "../../../../test-cases/rules/unconstructed-error-class/bundle-scope",
  );
  const config = join(root, "mixed.yml");
  const report = await api.check({ root, config });
  assert.deepEqual(report.incomplete, [
    {
      consumer: "unconstructed-error-class",
      file: join(root, "dist/vendor.min.js"),
      message: "value-flow extraction skipped by valueFlowExclude",
    },
  ]);
  assert.equal(report.rules[0].rule, "forbidden-dependencies");
  assert.match(report.warnings.join("\n"), /valueFlowExclude/);
  const miss = await api.check({ root, config: join(root, "miss.yml") });
  assert.equal(miss.incomplete, undefined);
  assert.deepEqual(miss.rules, []);
});
