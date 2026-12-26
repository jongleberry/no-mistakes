const assert = require("node:assert/strict");
const { readFile } = require("node:fs/promises");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const repository = join(__dirname, "../../../..");

for (const [fixture, snapshot, cases] of [
  [
    "forbidden-lint-suppressions/included",
    "included_comments",
    { explicit: ".no-mistakes", project: "project" },
  ],
  [
    "finite-set-consistency/registry",
    "registry_literals",
    {
      missing_and_stale: ".no-mistakes",
      complete: "pass",
      supplemental: "supplemental",
      unsupported: "computed",
      unsupported_types: "unsupported",
      advisory: "advise",
      missing_target: "missing",
    },
  ],
]) {
  test(
    `async and batched checks match the CLI snapshot for ${fixture}`,
    { skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node") },
    async () => {
      const { check, analyzeProject } = require("../../index.js");
      const root = join(repository, "test-cases/rules", fixture);
      const saved = await readFile(
        join(repository, "crates/no-mistakes-cli/tests/common/snapshots", `${snapshot}.snap`),
        "utf8",
      );
      const expected = JSON.parse(saved.slice(saved.indexOf("{")));
      for (const [name, config] of Object.entries(cases)) {
        const options = { root, config: join(root, `${config}.yml`) };
        const standalone = await check(options);
        const batch = await analyzeProject({ ...options, reports: [{ type: "check" }] });
        assert.deepEqual(batch.reports[0].result, standalone);
        const report = expected[name].report;
        // The CLI harness annotates each row with the corresponding fixture text.
        for (const row of [...report.rules, ...report.advisories]) delete row.sourceLine;
        assert.deepEqual(standalone, report);
      }
    },
  );
}
