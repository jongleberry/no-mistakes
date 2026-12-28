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

test(
  "selected SQL declarations have the same source locations in CLI, Node and mixed batches",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const api = require("../../index.js");
    const root = join(__dirname, "../../../../test-cases/codebase-analysis/sql-relations/fixture");
    const file = "src/queries.mts";
    const files = [file, "src/execute.mts"];
    const sqlConstants = ["insertItem", "resetInventory", "removeRows"].map((name) => ({
      module: file,
      name,
    }));
    const defaults = { files, importSpecifier: "db" };
    const selected = { ...defaults, sqlConstants };
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const args = [
      "sql-relations",
      "--root",
      root,
      ...files,
      "--import-specifier",
      "db",
      "--json",
      ...sqlConstants.flatMap(({ name }) => ["--sql-constant", `${file}#${name}`]),
    ];
    const expected = JSON.parse(execFileSync(cli, args, { encoding: "utf8" }));
    const call = { file: files[1], line: 4, reason: "unread-argument" };
    const baseline = { relations: [], qualifiers: [], unresolved: [call] };
    assert.deepEqual(expected.relations, [
      { file, line: 1, relation: "items", access: "write" },
      { file, line: 3, relation: "inventory", access: "write" },
    ]);
    assert.deepEqual(expected.unresolved, [call, { file, line: 5, reason: "dynamic-relation" }]);
    assert.deepEqual(await api.sqlRelations({ root, ...defaults }), baseline);
    assert.deepEqual(await api.sqlRelations({ root, ...selected }), expected);
    const { reports } = await api.analyzeProject({
      root,
      reports: [defaults, selected].map((options) => ({ type: "sqlRelations", ...options })),
    });
    assert.deepEqual(
      reports.map(({ result }) => result),
      [baseline, expected],
    );
    const bad = { ...defaults, sqlConstants: [{ module: file, name: "bad.name" }] };
    await assert.rejects(api.sqlRelations({ root, ...bad }), /expected FILE#NAME/);
    await assert.rejects(
      api.analyzeProject({ root, reports: [{ type: "sqlRelations", ...bad }] }),
      /expected FILE#NAME/,
    );
  },
);

test(
  "SQL selectors preserve hashes in paths and reject absent exports",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const api = require("../../index.js");
    const root = join(__dirname, "../../../../test-cases/codebase-analysis/sql-relations/fixture");
    const file = "src/query#archive.mts";
    const options = (name) => ({ files: [file], sqlConstants: [{ module: file, name }] });
    const result = await api.sqlRelations({ root, ...options("statement") });
    assert.deepEqual(result.relations, [
      { file, line: 1, relation: "archived_items", access: "read" },
    ]);
    const missing = options("missingQuery");
    const error = /src\/query#archive\.mts.*missingQuery/;
    await assert.rejects(api.sqlRelations({ root, ...missing }), error);
    await assert.rejects(
      api.analyzeProject({ root, reports: [{ type: "sqlRelations", ...missing }] }),
      error,
    );
  },
);
