const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test(
  "compiled column CHECK rule shares async CJS, ESM and prepared reports",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const root = join(
      __dirname,
      "../../../test-cases/rules/postgres-column-check-constraints/fixture/fail",
    );
    const pending = cjs.check({ root });
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(report.warnings, []);
    assert.deepEqual(report.rules, []);
    const missing = report.advisories.find(
      (finding) => finding.target === "column:metrics.missing_count",
    );
    assert.equal(missing?.file, "schema.sql");
    assert.ok(missing.line > 1);
    assert.ok(!report.advisories.some((finding) => finding.target === "column:metrics.ge_count"));
    assert.deepEqual(await esm.check({ root }), report);
    const batch = await cjs.analyzeProject({
      root,
      reports: [{ type: "check", id: "column-checks" }],
    });
    assert.deepEqual(batch.reports[0].result, report);
    const config = join(root, "../../configs/report.yml");
    const reported = await cjs.check({ root, config });
    assert.deepEqual(reported.advisories, []);
    assert.deepEqual(reported.rules, report.advisories);
  },
);

test(
  "compiled column CHECK proofs accept nullable OR branches and retain negative controls",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = join(
      __dirname,
      "../../../test-cases/rules/postgres-column-check-constraints/fixture/disjunctions",
    );
    const config = join(root, "../../configs/catalog-migrations.yml");
    const report = await api.check({ root, config });
    const targets = report.advisories.map((finding) => finding.target).sort();
    assert.deepEqual(
      targets,
      [
        "nested_unsafe_count",
        "nonnull_count",
        "unknown_count",
        "unsafe_count",
        "unvalidated_or_count",
        "weak_or_count",
        "wrong_null_count",
      ]
        .map((column) => `column:metrics.${column}`)
        .sort(),
    );
    const prepared = await api.analyzeProject({ root, reports: [{ type: "check", config }] });
    assert.deepEqual(prepared.reports[0].result, report);
  },
);

test(
  "compiled column CHECK replay uses type absence in freshly created schemas",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const fixtures = join(
      __dirname,
      "../../../test-cases/rules/postgres-column-check-constraints/fixture",
    );
    const root = join(fixtures, "domain-cast-fresh-schema");
    const report = await api.check({ root });
    assert.deepEqual(report.warnings, []);
    assert.deepEqual(
      report.rules.map((finding) => finding.target),
      ["column:public.items.item_count"],
    );
    const prepared = await api.analyzeProject({ root, reports: [{ type: "check" }] });
    assert.deepEqual(prepared.reports[0].result, report);

    const partial = await api.check({ root: join(fixtures, "domain-cast-shadowing") });
    assert.deepEqual(
      partial.rules.map((finding) => finding.target),
      ["column:public.items.item_count"],
    );
    assert.match(partial.warnings.join("\n"), /incomplete migration evidence/);

    const deferredRoot = join(fixtures, "deferred-cascade");
    const deferred = await api.check({ root: deferredRoot });
    assert.deepEqual(
      deferred.rules.map((finding) => finding.target),
      ["column:via_op_items.item_count", "column:via_cast_items.item_count", "table:via_op_items"],
    );
    assert.match(deferred.warnings.join("\n"), /incomplete migration evidence/);
    const batch = await api.analyzeProject({ root: deferredRoot, reports: [{ type: "check" }] });
    assert.deepEqual(batch.reports[0].result, deferred);
  },
);
