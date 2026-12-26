const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "subscript writes retain relations and the incomplete diagnostic on both surfaces",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const root = join(__dirname, "../../../../test-cases/codebase-analysis/sql-relations/fixture");
    const file = "src/subscript-targets.ts";
    const importSpecifier = "@example/db";
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const args = [
      "sql-relations",
      "--root",
      root,
      "--import-specifier",
      importSpecifier,
      "--sql-tag",
      "@example/db#sql",
      "--format",
      "json",
      file,
    ];
    const report = await require("../../index.js").sqlRelations({
      root,
      files: [file],
      importSpecifier,
      sqlTags: [{ module: importSpecifier, name: "sql" }],
    });
    assert.deepEqual(JSON.parse(execFileSync(cli, args, { encoding: "utf8" })), report);
    assert.deepEqual(report.relations, [
      { file, line: 3, relation: "bins", access: "write" },
      { file, line: 3, relation: "feed", access: "read" },
      { file, line: 4, relation: "bins", access: "write" },
      { file, line: 5, relation: "warehouse.bins", access: "write" },
    ]);
    assert.deepEqual(
      report.unresolved,
      [3, 4, 5, 6].map((line) => ({ file, line, reason: "unparsed-template" })),
    );
  },
);
