const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { mkdtempSync, rmSync, writeFileSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { dirname, join, resolve } = require("node:path");
const test = globalThis.test || require("node:test").test;

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const cli =
  process.env.NO_MISTAKES_TEST_CLI_PATH ||
  (addon?.endsWith(".node") &&
    join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes"));
const repository = join(__dirname, "../../../..");

// The consumer check reads the text of the growth message, so feed it one that
// the built CLI wrote, not a saved copy.
test("the consumer check reads the built CLI's catalog growth message", { skip: !cli }, (t) => {
  const root = join(repository, "test-cases/rules/postgres-catalog-counts/moved");
  const checked = spawnSync(
    resolve(repository, cli),
    [
      "--lock-timeout",
      "0",
      "check",
      "--root",
      ".",
      "--config",
      "both.yml",
      "--format",
      "json",
      "--include-sql-verdicts",
    ],
    { cwd: root, encoding: "utf8" },
  );
  assert.equal(checked.status, 1, checked.stderr);
  const [finding] = JSON.parse(checked.stdout).rules;
  assert.match(finding.message, /; added objects: .+; queries\/middle\.sql rose from 3 to 4 \(/);

  const scratch = mkdtempSync(join(tmpdir(), "catalog-growth-"));
  t.onTestFinished
    ? t.onTestFinished(() => rmSync(scratch, { recursive: true, force: true }))
    : t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const report = join(scratch, "report.json");
  writeFileSync(report, checked.stdout);
  const read = spawnSync(
    process.execPath,
    [join(repository, ".github/scripts/consumer-catalog.mts"), report, "both-pinned.json", "both.json"],
    { cwd: root, encoding: "utf8" },
  );
  assert.equal(read.status, 0, read.stderr);
});
