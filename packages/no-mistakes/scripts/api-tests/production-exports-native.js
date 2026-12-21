const assert = require("node:assert/strict");
const { normalizeCheckFailurePaths } = require("../check-policy-test-helpers");
const { cp, mkdtemp, realpath, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

const CASES = [
  {
    name: "rust",
    expected: ["crate_test_only", "reexported_test_only", "test_only_helper", "used_in_file_only"],
  },
  {
    name: "csharp",
    expected: ["InternalTestFixture", "SameFileHelper", "TestOnlyBuilder"],
  },
  {
    name: "swift",
    expected: [
      "AliasedTestOnly",
      "TestOnlyAlias",
      "TestOnlyToken",
      "internalTestHelper",
      "sameFileHelper",
    ],
  },
];

for (const { name, expected } of CASES) {
  test(
    `compiled production-exports-only-used-by-tests native ${name} preserves async check and analyzeProject parity`,
    { skip: !addon?.endsWith(".node") },
    async () => {
      const cjs = require("../../index.js");
      const esm = await import("../../index.mjs");
      const directory = await mkdtemp(join(tmpdir(), `no-mistakes-native-exports-${name}-`));
      const project = join(directory, "project");
      try {
        await cp(
          join(
            __dirname,
            `../../../../test-cases/rules/production-exports-only-used-by-tests/fixture/native/${name}`,
          ),
          project,
          { recursive: true },
        );
        const root = await realpath(project);
        const options = { root, config: join(root, "default.yml") };
        const pending = cjs.check(options);
        assert.ok(pending instanceof Promise);
        const report = await pending;
        const batched = await esm.analyzeProject({ ...options, reports: [{ type: "check" }] });
        assert.deepEqual(
          normalizeCheckFailurePaths(batched.reports[0].result),
          normalizeCheckFailurePaths(report),
        );
        const targets = report.rules
          .filter((row) => row.rule === "production-exports-only-used-by-tests")
          .map((row) => row.target)
          .sort();
        assert.deepEqual(targets, expected);
      } finally {
        await rm(directory, { recursive: true, force: true });
      }
    },
  );
}
