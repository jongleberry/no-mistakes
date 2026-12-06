const assert = require("node:assert/strict");
const { test } = require("node:test");
const { normalizeLcovRecords, normalizeLcovSourcePath } = require("./native-lcov-normalize.cjs");

test("normalizes Windows, macOS, symlink, and relative LCOV paths while dropping foreign paths", () => {
  assert.equal(
    normalizeLcovSourcePath(
      String.raw`\\?\d:\a\no-mistakes\no-mistakes\crates\no-mistakes-invocation\tests\..\src\invocation\child\process_tree\windows.rs`,
      ["D:/a/no-mistakes/no-mistakes"],
      "crates/no-mistakes-invocation",
    ),
    "crates/no-mistakes-invocation/src/invocation/child/process_tree/windows.rs",
  );
  assert.equal(
    normalizeLcovSourcePath(
      "/Users/runner/work/no-mistakes/no-mistakes/crates/no-mistakes-napi/src/filesystem.rs",
      ["/Users/runner/work/no-mistakes/no-mistakes"],
      "crates/no-mistakes-napi",
    ),
    "crates/no-mistakes-napi/src/filesystem.rs",
  );
  assert.equal(
    normalizeLcovSourcePath(
      "/Users/runner/work/other-repo/crates/no-mistakes-napi/src/filesystem.rs",
      ["/Users/runner/work/no-mistakes/no-mistakes"],
      "crates/no-mistakes-napi",
    ),
    null,
  );
  assert.equal(
    normalizeLcovSourcePath(
      "crates/no-mistakes-napi/../../../outside.rs",
      ["/Users/runner/work/no-mistakes/no-mistakes"],
      "crates/no-mistakes-napi",
    ),
    null,
  );
  const normalized = normalizeLcovRecords(
    [
      "TN:\r",
      String.raw`SF:D:\a\no-mistakes\no-mistakes\crates\no-mistakes-napi\src\filesystem\windows.rs` +
        "\r",
      "DA:14,1\r",
      "end_of_record\r",
      "SF:D:/other/crates/no-mistakes-napi/src/lib.rs\r",
      "DA:1,1\r",
      "end_of_record\r",
    ].join("\n"),
    ["D:/a/no-mistakes/no-mistakes"],
    "crates/no-mistakes-napi",
    "lcov.info",
  );
  assert.equal(
    normalized,
    [
      "TN:",
      "SF:crates/no-mistakes-napi/src/filesystem/windows.rs",
      "DA:14,1",
      "end_of_record",
      "",
    ].join("\n"),
  );
});
