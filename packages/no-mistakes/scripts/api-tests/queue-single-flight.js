const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "queueCheck and aggregate check agree on single-flight ordering",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const api = require("../../index.js");
    for (const scenario of ["different", "shared"]) {
      const root = join(__dirname, "../../../../test-cases/rules/queue-single-flight", scenario);
      const options = { root, config: ".no-mistakes.yml" };
      const findings = await api.queueCheck(options);
      assert.deepEqual(findings, (await api.check(options)).queues);
      assert.deepEqual(
        findings.map((row) => row.kind),
        scenario === "different" ? ["single-flight-ordering"] : [],
      );
    }
  },
);
