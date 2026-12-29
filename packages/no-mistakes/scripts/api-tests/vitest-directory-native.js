const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test(
  "Vitest plans and direct targets share the config working directory",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const root = join(
      __dirname,
      "../../../../test-cases/codebase-analysis/vitest-working-directory/fixture",
    );
    const options = { root, framework: "vitest" };
    const files = ["pkg/src/count.test.ts"];
    const plan = await api.testsPlan({
      ...options,
      fullSuiteThreshold: "off",
      changedFiles: ["pkg/src/count.ts"],
    });
    const direct = await api.testsTargets({ ...options, files });
    assert.equal(plan.selectedTests[0].testFile, files[0]);
    assert.deepEqual(plan.selectedTests[0].targets, direct.tests[0].targets);
    const [target] = direct.tests[0].targets;
    assert.equal(target.cwd, "pkg");
    assert.equal(target.config, "vite.config.ts");
    assert.deepEqual(target.runnerArgs, ["--config", "vite.config.ts", "src/count.test.ts"]);
    const [group] = plan.executionTargets;
    assert.equal(group.cwd, target.cwd);
    assert.equal(group.config, target.config);
    assert.deepEqual([...group.runnerArgs, ...group.testFiles], target.runnerArgs);
  },
);

test(
  "Vitest impacted checks keep identical package commands separate",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const root = join(
      __dirname,
      "../../../../test-cases/codebase-analysis/vitest-twin-directories/fixture",
    );
    const expected = JSON.parse(
      readFileSync(
        join(
          __dirname,
          "../../../../test-cases/codebase-analysis/vitest-twin-directories/checks.json",
        ),
        "utf8",
      ),
    );
    const changedFiles = ["one/src/count.test.ts", "two/src/count.test.ts"];
    const report = await api.impactedChecks({ root, changedFiles });
    assert.deepEqual(report.checks, expected.checks);
  },
);
