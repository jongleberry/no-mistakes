const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test("Kotlin plans and direct targets use the same Gradle task", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = join(__dirname, "../../../../fixtures/napi/kotlin-orchard");
  const files = ["grove", "mill", "shed", "basket"].map(
    (p) => p + "/src/commonTest/kotlin/PearTest.kt",
  );
  const options = { root, framework: "kotlin" };
  const plan = await api.testsPlan({ fullSuiteThreshold: "off", ...options, changedFiles: files });
  const direct = await api.testsTargets({ ...options, files });
  assert.deepEqual(plan.warnings.map((w) => w.file).sort(), [files[3], files[2]]);
  assert.deepEqual(direct.warnings, plan.warnings);
  for (const [i, task] of ["jvmTest", "desktopTest", "test", "test"].entries()) {
    const selected = plan.selectedTests.find((t) => t.testFile === files[i]);
    assert.deepEqual(selected.targets, direct.tests.find((t) => t.testFile === files[i]).targets);
    assert.equal(selected.targets[0].baseCommand.at(-1), task);
    assert.deepEqual(selected.targets[0].runnerArgs, ["--tests", "PearTest"]);
  }
  const single = await api.testsPlan({
    fullSuiteThreshold: "off",
    root: join(root, "grove"),
    framework: "kotlin",
    changedFiles: ["src/commonTest/kotlin/PearTest.kt"],
  });
  assert.deepEqual(single.executionTargets[0].baseCommand, ["gradle", "jvmTest"]);
});
