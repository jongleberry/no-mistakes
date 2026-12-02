const assert = require("node:assert/strict");
const { policyAdvisories } = require("./check-policy-test-helpers");
const { spawnSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

for (const mode of ["report", "advise", "ignore"]) {
  test(
    `compiled mutable registry effort preserves async CLI and shared-report parity: ${mode}`,
    {
      skip: !addon?.endsWith(".node"),
    },
    async () => {
      const cjs = require("../index.js");
      const root = join(
        __dirname,
        "../../../test-cases/rules/postgres-no-mutable-sql-registry/fixture/effort-low",
      );
      const options = { root, config: join(root, `.no-mistakes-${mode}.yml`) };
      const pending = cjs.check(options);
      assert.ok(pending instanceof Promise);
      const low = await pending;
      assert.deepEqual(
        low.rules.map(({ line }) => line),
        mode === "report" ? [10] : [],
      );
      assert.deepEqual(
        policyAdvisories(low).map(({ line }) => line),
        mode === "advise" ? [10] : [],
      );
      const request = {
        ...options,
        reports: [
          { type: "check", id: "low", effort: "low" },
          { type: "check", id: "max", effort: "max" },
        ],
      };
      const batch = await cjs.analyzeProject(request);
      assert.deepEqual(batch.reports.find((report) => report.id === "low").result, low);
      if (mode === "report") {
        const esm = await import("../index.mjs");
        const cli = process.env.NO_MISTAKES_TEST_CLI_PATH || join(dirname(addon), "no-mistakes");
        assert.deepEqual(await esm.check(options), low);
        const child = spawnSync(
          cli,
          ["check", "--root", root, "--config", options.config, "--format", "json"],
          { encoding: "utf8" },
        );
        assert.equal(child.error, undefined);
        assert.equal(child.status, 1, child.stderr);
        assert.deepEqual(JSON.parse(child.stdout), low);
        const max = await cjs.check({ ...options, effort: "max" });
        assert.deepEqual(batch.reports.find((report) => report.id === "max").result, max);
        assert.deepEqual(await esm.analyzeProject(request), batch);
      }
    },
  );
}
