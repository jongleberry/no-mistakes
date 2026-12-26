const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
test(
  "Quantified VALUES retain view writes and report incomplete rows",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const { sqlRelations } = require("../../index.js");
    const options = {
      root: join(__dirname, "../../../../fixtures/sql-relations/view-quantified"),
      files: ["query.ts"],
      importSpecifier: "@example/db",
    };
    const report = await sqlRelations(options);
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const args = [
      "sql-relations",
      "--root",
      options.root,
      "--import-specifier",
      options.importSpecifier,
      "--format",
      "json",
      ...options.files,
    ];
    assert.deepEqual(JSON.parse(execFileSync(cli, args, { encoding: "utf8" })), report);
    assert.deepEqual(report.relations, [
      { file: "query.ts", line: 3, relation: "iris_rows", access: "write" },
      { file: "query.ts", line: 6, relation: "iris_rows", access: "write" },
    ]);
    assert.deepEqual(report.unresolved, [
      { file: "query.ts", line: 8, reason: "unparsed-template" },
    ]);
  },
);
