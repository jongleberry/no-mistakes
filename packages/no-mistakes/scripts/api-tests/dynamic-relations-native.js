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

test(
  "identifier helpers preserve only proven relation positions",
  { skip: !compiled },
  async () => {
    const { sqlRelations, analyzeProject } = require("../../index.js");
    const root = join(repositoryRoot, "fixtures/sql-relations/identifier");
    const helper = {
      module: "./helpers.mts",
      name: "assertWhitelistedSqlIdentifier",
      argumentIndex: 0,
    };
    const options = { files: ["demo.mts"], sqlTags, importSpecifier: "db" };
    const enabled = { ...options, sqlIdentifierHelpers: [helper] };
    const limits = { timeout: 0, lockTimeout: 0 };
    const plain = await sqlRelations({ root, ...options, ...limits });
    const report = await sqlRelations({ root, ...enabled, ...limits });
    const write = (line) => ({
      file: "demo.mts",
      line,
      memberPath: "config.entityTable",
      access: "write",
    });
    assert.deepEqual(plain.dynamicRelations, [write(11)]);
    assert.deepEqual(report, { ...plain, dynamicRelations: [write(7), write(11)] });
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(
        dirname(process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH),
        process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes",
      );
    const args = [
      "sql-relations",
      "--timeout",
      "0",
      "--lock-timeout",
      "0",
      "--root",
      root,
      "--sql-tag",
      "sql-template-strings#default",
      "--import-specifier",
      "db",
      "--sql-identifier-helper",
      "./helpers.mts#assertWhitelistedSqlIdentifier:0",
      "--json",
      "demo.mts",
    ];
    assert.deepEqual(JSON.parse(execFileSync(cli, args, { encoding: "utf8" })), report);
    const batch = await analyzeProject({
      root,
      ...limits,
      reports: [options, enabled].map((o) => ({ type: "sqlRelations", ...o })),
    });
    assert.deepEqual(
      batch.reports.map((r) => r.result),
      [plain, report],
    );
    const pick = { ...helper, name: "pick", argumentIndex: 1 };
    const edges = { root, ...limits, files: ["edges.mts", "missing.mts"], sqlTags };
    const baseline = await sqlRelations(edges);
    const result = await sqlRelations({ ...edges, sqlIdentifierHelpers: [pick] });
    assert.deepEqual(result.dynamicRelations, [
      { file: "edges.mts", line: 7, memberPath: "config.source", access: "read" },
      { file: "edges.mts", line: 8, memberPath: "config.target", access: "write" },
      { file: "edges.mts", line: 36, memberPath: "config.direct", access: "read" },
    ]);
    assert.deepEqual(result.unresolved, baseline.unresolved);
    assert.ok(result.unresolved.some((r) => r.file === "missing.mts"));
    await assert.rejects(
      sqlRelations({ ...edges, sqlIdentifierHelpers: [pick, { ...pick, argumentIndex: 0 }] }),
      /conflicting argumentIndex/,
    );
    const configured = { files: ["input.mts"], sqlTags };
    const project = { root: join(root, "configured"), ...limits };
    const fromConfig = await sqlRelations({ ...project, ...configured });
    assert.deepEqual(fromConfig.dynamicRelations, [
      { file: "input.mts", line: 3, memberPath: "config.source", access: "read" },
    ]);
    const fromBatch = await analyzeProject({
      ...project,
      reports: [{ type: "sqlRelations", ...configured }],
    });
    assert.deepEqual(fromBatch.reports[0].result, fromConfig);
  },
);

for (const [fixture, failure] of [
  ["unknown-key", /unknownSetting/],
  ["invalid-yaml", /failed to parse/],
]) {
  test(
    `SQL relations retain rows and diagnose automatic config errors in ${fixture}`,
    { skip: !compiled },
    async () => {
      const { sqlRelations, analyzeProject } = require("../../index.js");
      const root = join(repositoryRoot, "fixtures/sql-relations", fixture);
      const file = "query.ts";
      const options = { files: [file], sqlTags };
      const reports = [{ type: "sqlRelations", ...options }];
      const report = await sqlRelations({ root, ...options });
      assert.deepEqual(report.relations, [
        { file, line: 2, relation: "inventory", access: "read" },
      ]);
      assert.equal(report.unresolved.length, 1);
      const [gap] = report.unresolved;
      assert.equal(gap.reason, "config-error");
      assert.match(gap.message, failure);
      const batch = await analyzeProject({ root, reports });
      assert.deepEqual(batch.reports[0].result, report);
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
        file,
      ];
      const run = (...extra) =>
        execFileSync(cli, [...args, ...extra], { encoding: "utf8", stdio: "pipe" });
      assert.deepEqual(JSON.parse(run()), report);
      const config = join(root, ".no-mistakes.yml");
      assert.throws(() => run("--config", config), /unexpected argument '--config'/);
      await assert.rejects(sqlRelations({ root, ...options, config }), /unknown field `config`/);
      await assert.rejects(analyzeProject({ root, reports, config }), failure);
    },
  );
}
