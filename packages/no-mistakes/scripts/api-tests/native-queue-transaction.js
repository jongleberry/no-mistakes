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

test(
  "reachable Python calls agree across CLI, async check and batched check",
  { skip: !addon?.endsWith(".node") },
  async () => {
    await assertNativeCheckParity({
      addon,
      fixtureRelativeDir:
        "../../../../test-cases/rules/dynamodb-access-safety/fixture/python-exiting-branches",
      configName: ".no-mistakes",
      tempPrefix: "python-exiting-",
      verify({ rules }) {
        const expected = {
          "celery_managed_reported.py": {
            publish_update: [15, 22, 30, 39, 48, 55, 73, 81, 117],
            unanalyzable: [65],
          },
          "dynamo_managed_reported.py": {
            scan: [10, 16, 23, 31, 39, 45, 61, 68, 99],
            unanalyzable: [54],
          },
          "celery_cleanup_reported.py": {
            publish_sample: [15, 36, 56, 66, 74, 92, 102, 110, 128, 148],
            unanalyzable: [24, 44, 138],
          },
          "dynamo_cleanup_reported.py": {
            scan: [11, 30, 49, 58, 65, 82, 91, 98, 115, 133],
            unanalyzable: [19, 37, 124],
            "unbounded-paginator": [45],
          },
          "celery_reported.py": {
            dispatch_sample: [16, 25, 50, 73, 97, 107, 112, 113, 114, 122, 128, 144, 153, 184],
            unanalyzable: [60, 71, 84, 117, 120, 163, 174, 194],
          },
          "dynamo_reported.py": {
            scan: [11, 19, 43, 64, 86, 95, 99, 100, 101, 109, 115, 130, 138, 166],
            unanalyzable: [52, 62, 74, 104, 107, 147, 157, 175],
          },
        };
        assert.deepEqual(
          rules.map(({ file, line, target }) => [file, line, target]).sort(),
          Object.entries(expected)
            .flatMap(([file, targets]) =>
              Object.entries(targets).flatMap(([target, lines]) =>
                lines.map((line) => [file, line, target]),
              ),
            )
            .sort(),
        );
        return true;
      },
    });
  },
);
