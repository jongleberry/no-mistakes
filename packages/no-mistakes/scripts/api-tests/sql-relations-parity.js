const { execFileSync } = require("node:child_process");
const { dirname } = require("node:path");
const { assert, join, repositoryRoot } = require("./context");

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addon?.endsWith(".node");

async function assertSqlRelationsParity(fixture) {
  const { sqlRelations } = require("../../index.js");
  const options = {
    root: join(repositoryRoot, "fixtures/sql-relations", fixture),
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
  return report;
}

module.exports = { compiled, assertSqlRelationsParity };
