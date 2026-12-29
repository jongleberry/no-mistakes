const { assert, join, repositoryRoot, test } = require("./context");
const { readFileSync } = require("node:fs");
const load = (file) => JSON.parse(readFileSync(file, "utf8"));
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test("wide plans report the full suite through the async API", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = join(repositoryRoot, "test-cases/test-plan/threshold");
  const options = { root, framework: "vitest", changedFiles: ["shared.ts"] };
  for (const fullSuiteThreshold of [undefined, 10, "75%"]) {
    const plan = await api.testsPlan({ ...options, fullSuiteThreshold });
    assert.equal(plan.fallbackTriggered, true);
    assert.match(plan.fallbackReason, /Run the full suite.*21 of 21/);
    assert.deepEqual(plan.selectedTests, []);
    assert.equal(plan.executionTargets, undefined);
  }
  const full = await api.testsPlan({ ...options, fullSuiteThreshold: "off" });
  assert.equal(full.selectedTests.length, 21);
  assert.deepEqual(await api.testsPlan({ ...options, fullSuiteThreshold: 21 }), full);
  await assert.rejects(api.testsPlan({ ...options, fullSuiteThreshold: "101%" }));
});

test(
  "the default recommends the suite only above half of scoped files",
  { skip: !compiled },
  async () => {
    const { testsPlan } = require("../../index.js");
    const root = join(repositoryRoot, "test-cases/test-plan/threshold");
    const options = { root, framework: "vitest", changedFiles: ["shared.ts"] };
    for (const [glob, selection] of [
      ["case-01.test.ts", "1 of 1 test"],
      ["case-0[12].test.ts", "2 of 2 tests"],
    ]) {
      const plan = await testsPlan({ ...options, includeGlob: [glob] });
      assert.equal(
        plan.fallbackReason,
        `Run the full suite. Selected ${selection}, exceeding the threshold of 50%.`,
      );
      assert.deepEqual(plan.selectedTests, []);
    }
    const half = {
      ...options,
      includeGlob: ["case-0[12].test.ts"],
      changedFiles: ["case-01.test.ts"],
    };
    const plan = await testsPlan(half);
    assert.equal(plan.selectedTests.length, 1);
    assert.deepEqual(plan, await testsPlan({ ...half, fullSuiteThreshold: "off" }));
  },
);

test(
  "saved plan readers reject omitted details with the original recommendation",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const root = join(repositoryRoot, "test-cases/tests-audit");
    const plan = join(root, "compact.json");
    const planJson = load(plan);
    const hint =
      /Run the full suite\. Selected 5 of 5.*--full-suite-threshold off.*fullSuiteThreshold/;
    for (const source of [{ plan }, { planJson }, { planJson: JSON.stringify(planJson) }]) {
      await assert.rejects(api.testsWhy({ ...source, test: "tests/executed.test.mts" }), hint);
      await assert.rejects(api.testsGraph(source), hint);
      await assert.rejects(api.testsGraphMermaid(source), hint);
    }
    const audit = join(root, "compact-plan.json");
    const observations = join(root, "changed-test-observations.json");
    await assert.rejects(api.testsAudit({ plan: audit, observations }), hint);
    await assert.rejects(
      api.testsAudit({ planJson: load(audit), observationsJson: load(observations) }),
      hint,
    );
  },
);

test("planning artifacts reject a compact result before publishing it", () => {
  const { completeResult } = require("../../planning-impact-artifacts-inputs");
  const { camelizeValue } = require("../../planning-artifact-inputs");
  const result = camelizeValue(load(join(repositoryRoot, "test-cases/tests-audit/compact.json")));
  const reports = [{ id: "plan", type: "testsPlan", result }];
  assert.throws(
    () => completeResult({ reports }, reports),
    /Run the full suite.*fullSuiteThreshold/,
  );
});

test("report size limits apply per native JSON plan", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = join(repositoryRoot, "test-cases/test-plan/report-size");
  const options = { framework: "vitest", changedFiles: ["shared.ts"], fullSuiteThreshold: "off" };
  const full = await api.testsPlan({ root, ...options, reportSizeLimit: "off" });
  assert.equal(full.selectedTests.length, 1);
  const limited = { ...options, reportSizeLimit: 100 };
  const compact = await api.testsPlan({ root, ...limited });
  assert.match(compact.fallbackReason, /at least 101 characters.*limit of 100/);
  assert.deepEqual(compact.selectedTests, []);
  assert.equal(compact.executionTargets, undefined);
  const batch = await api.analyzeProject({
    root,
    reports: [
      { type: "testsPlan", ...limited },
      { type: "testsPlan", ...options },
    ],
  });
  assert.deepEqual(
    batch.reports.map((r) => r.result),
    [compact, full],
  );
  for (const reportSizeLimit of [-1, 1.5, "1%", null, NaN, Infinity]) {
    await assert.rejects(api.testsPlan({ root, ...options, reportSizeLimit }), /reportSizeLimit/);
    await assert.rejects(
      api.analyzeProject({
        root,
        reports: [{ type: "testsPlan", ...options, reportSizeLimit }],
      }),
      /reportSizeLimit/,
    );
  }
});
