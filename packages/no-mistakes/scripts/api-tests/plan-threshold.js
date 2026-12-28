const { assert, join, repositoryRoot, test } = require("./context");
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test("wide plans report the full suite through the async API", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = join(repositoryRoot, "test-cases/test-plan/threshold");
  const options = { root, framework: "vitest", changedFiles: ["shared.ts"] };
  for (const fullSuiteThreshold of [undefined, 20, "75%"]) {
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
