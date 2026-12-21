const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { assertNativeCheckParity } = require("./native-check-parity");
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "native transaction submissions agree across CLI, async check and batched check",
  { skip: !addon?.endsWith(".node") },
  async () => {
    await assertNativeCheckParity({
      addon,
      fixtureRelativeDir: "../../../../test-cases/rules/queue-no-enqueue-in-transaction/native",
      configName: ".no-mistakes",
      tempPrefix: "native-queue-",
      verify(report) {
        assert.deepEqual(report.rules.map((finding) => finding.import).sort(), [
          "WriteMessages",
          "WriteMessages",
          "WriteMessages",
          "dispatch",
          "dispatch",
          "perform_async",
          "perform_async",
          "perform_later",
          "send_result",
        ]);
        assert.equal(report.advisories.length, 4);
        return true;
      },
    });
  },
);
