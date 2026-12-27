const { assertNativeCheckParity } = require("./native-check-parity");
const assert = require("node:assert/strict");
const { basename } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

const python = ["sample.py", 1, "F401"];
const go = ["sample.go", 3, "errcheck"];

for (const [configName, expected] of [
  [".no-mistakes", [go, ["sample.js", 1, "no-console"], python]],
  ["python", [python]],
  ["go", [go]],
  ["typescript", [["cases/mixed.ts", 1, "no-console"], go, python]],
  ["unsupported", []],
  ["disabled", []],
  ["broken", []],
]) {
  test(
    `compiled Python and Go lint suppressions preserve CLI, async and batched parity for ${configName}`,
    { skip: !addon?.endsWith(".node") },
    async () => {
      await assertNativeCheckParity({
        addon,
        staticProjects: true,
        fixtureRelativeDir: "../../../../test-cases/rules/forbidden-lint-suppressions/python-go",
        configName,
        tempPrefix: "no-mistakes-python-go-suppression-",
        verify(report) {
          assert.deepEqual(
            report.rules.map((row) => [row.file, row.line, row.target]),
            expected,
          );
          if (configName === "unsupported") {
            assert.equal(report.warnings.length, 1);
            assert.match(report.warnings[0], /matches no supported source files/);
          } else {
            assert.deepEqual(report.warnings, []);
          }
          assert.deepEqual(
            (report.incomplete ?? []).map((entry) => basename(entry.file)),
            configName === "broken" ? ["broken.go", "broken.py"] : [],
          );
          return expected.length > 0 || configName === "broken";
        },
      });
    },
  );
}
