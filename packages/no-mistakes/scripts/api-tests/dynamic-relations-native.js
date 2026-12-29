const { execFileSync } = require("node:child_process");
const { dirname } = require("node:path");
const { assert, test, join, repositoryRoot } = require("./context");
const { compiled } = require("./sql-relations-parity");

const root = join(repositoryRoot, "fixtures/sql-relations/runtime");
const sqlTags = [{ module: "sql-template-strings", name: "default" }];

test("runtime relation access agrees across CLI, Node and batch", { skip: !compiled }, async () => {
  const { sqlRelations, analyzeProject } = require("../../index.js");
  const file = "query.ts";
  const options = { files: [file], sqlTags, importSpecifier: "@example/db" };
  const report = await sqlRelations({ root, ...options });
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(
      dirname(process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH),
      process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes",
    );
  const args = [
    "sql-relations",
    "--root",
    root,
    "--sql-tag",
    "sql-template-strings#default",
    "--import-specifier",
    options.importSpecifier,
    "--json",
    file,
  ];
  assert.deepEqual(JSON.parse(execFileSync(cli, args, { encoding: "utf8" })), report);
  const batch = await analyzeProject({ root, reports: [{ type: "sqlRelations", ...options }] });
  assert.deepEqual(batch.reports[0].result, report);
  const memberPath = "settings.storage.bucket";
  assert.deepEqual(report, {
    relations: [12, 15].map((line) => ({ file, line, relation: "ledger", access: "read" })),
    dynamicRelations: [
      { file, line: 5, memberPath, access: "write" },
      { file, line: 9, memberPath, access: "read" },
    ],
    qualifiers: [],
    unresolved: [
      { file, line: 5, reason: "unparsed-template" },
      ...[5, 9, 15].map((line) => ({ file, line, reason: "unread-append" })),
    ],
  });
});

test("only complete table slots with static paths qualify", { skip: !compiled }, async () => {
  const file = "positions.ts";
  const report = await require("../../index.js").sqlRelations({
    root,
    files: [file],
    sqlTags,
    relations: ["unrelated"],
  });
  assert.deepEqual(report.relations, []);
  assert.deepEqual(report.dynamicRelations, [
    { file, line: 5, memberPath: "options.target", access: "write" },
    { file, line: 9, memberPath: "options.other", access: "read" },
    { file, line: 9, memberPath: "options.source", access: "read" },
    { file, line: 15, memberPath: "options.source", access: "read" },
    { file, line: 16, memberPath: "options.target", access: "write" },
  ]);
});

test("appended templates use the complete statement for access", { skip: !compiled }, async () => {
  const files = ["interpolations.ts", "continued.ts"];
  const report = await require("../../index.js").sqlRelations({ root, files, sqlTags });
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(
      dirname(process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH),
      process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes",
    );
  const args = [
    "sql-relations",
    "--root",
    root,
    "--sql-tag",
    "sql-template-strings#default",
    "--json",
    ...files,
  ];
  assert.deepEqual(JSON.parse(execFileSync(cli, args, { encoding: "utf8" })), report);
  const file = files[0];
  assert.deepEqual(report.dynamicRelations, [
    { file, line: 5, memberPath: "options.source", access: "read" },
    { file, line: 6, memberPath: "options.source", access: "read" },
    { file, line: 7, memberPath: "options.source", access: "read" },
    { file, line: 7, memberPath: "options.target", access: "write" },
  ]);
  assert.deepEqual(report.unresolved, [
    { file: files[1], line: 4, reason: "unread-append" },
    { file: files[1], line: 5, reason: "unparsed-template" },
    { file, line: 5, reason: "dynamic-relation" },
    { file, line: 6, reason: "unparsed-template" },
    ...[7, 8, 9].map((line) => ({ file, line, reason: "dynamic-relation" })),
    { file, line: 9, reason: "unparsed-template" },
  ]);
});
