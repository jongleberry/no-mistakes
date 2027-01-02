const { execFileSync } = require("node:child_process");
const { dirname } = require("node:path");
const { assert, test, join, repositoryRoot } = require("./context");
const { compiled } = require("./sql-relations-parity");

const sqlTags = [{ module: "sql-template-strings", name: "default" }];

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
        "--lock-timeout",
        "0",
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
