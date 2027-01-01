const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test("Python runner targets match the plan", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = join(__dirname, "../../../../test-cases/codebase-analysis/python-runner/fixture");
  const files = ["service/tests/test_message.py"];
  const options = { root, framework: "python", config: "django.yml" };
  const direct = await api.testsTargets({ ...options, files });
  const plan = await api.testsPlan({ ...options, changedFiles: files, fullSuiteThreshold: "off" });
  const [target] = direct.tests[0].targets;
  assert.deepEqual(plan.selectedTests[0].targets, [target]);
  assert.equal(target.cwd, "service");
  assert.deepEqual(target.baseCommand, ["python", "-m", "django", "test"]);
  assert.deepEqual(target.runnerArgs, ["tests.test_message", "--settings=settings"]);
  const result = await api.testsTargets({ root, framework: "python", files });
  assert.equal(result.warnings[0].type, "python-django-runner");
});
