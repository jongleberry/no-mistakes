const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test(
  "compiled relational storage rule shares async CJS, ESM and prepared reports",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const root = join(
      __dirname,
      "../../../test-cases/rules/postgres-relational-storage/fixture/fail",
    );
    const pending = cjs.check({ root });
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(report.warnings, []);
    assert.equal(report.rules.length, 7);
    assert.ok(
      report.rules.some(
        (finding) =>
          finding.target === "column:orders.owner_id" &&
          finding.message.includes("uuid identifier"),
      ),
    );
    assert.ok(
      report.rules.some(
        (finding) =>
          finding.target === "column:orders.coupon_ids" && finding.message.includes("uuid[] array"),
      ),
    );
    assert.ok(!report.rules.some((finding) => finding.target === "column:orders.customer_id"));
    assert.deepEqual(await esm.check({ root }), report);
    const batch = await cjs.analyzeProject({
      root,
      reports: [{ type: "check", id: "relational-storage" }],
    });
    assert.deepEqual(batch.reports[0].result, report);
    const encodedConfig = join(root, "../../configs/encoded.yml");
    const encodedReport = await cjs.check({ root, config: encodedConfig });
    assert.equal(encodedReport.rules.length, 7);
    assert.ok(
      encodedReport.rules.some((finding) => finding.message.includes("user_id identifier")),
    );
    assert.ok(
      !encodedReport.rules.some((finding) => finding.message.includes("column type user_id")),
    );
  },
);
