const assert = require("node:assert/strict");
const { execFileSync, spawnSync } = require("node:child_process");
const { dirname, join } = require("node:path");

const envBase = join(__dirname, "../../../test-cases/rules/github-actions-env-policy");
const commandBase = join(__dirname, "../../../test-cases/rules/github-actions-run-command-policy");
const dockerBase = join(__dirname, "../../../test-cases/rules/github-actions-docker-host-ports");

async function assertParity(root, config, rule, needle, expected, cleanFile) {
  const cjs = require("../index.js");
  const esm = await import("../index.mjs");
  const options = { root, config };
  const pending = cjs.check(options);
  assert.ok(pending instanceof Promise);
  const report = await pending;
  assert.ok(
    report.rules.some((row) => row.rule === rule && row.message.includes(needle)),
    JSON.stringify(report.rules, null, 2),
  );
  assert.deepEqual(await esm.check(options), report);
  assert.equal(report.rules.length, expected);
  assert.ok(
    !report.rules.some((row) => row.file === cleanFile),
    `clean twin ${cleanFile} reported`,
  );
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(
      dirname(process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH),
      process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes",
    );
  const child = spawnSync(cli, ["check", "--root", root, "--config", config, "--format", "json"], {
    encoding: "utf8",
  });
  assert.equal(child.error, undefined);
  assert.equal(child.status, 1, child.stderr);
  assert.deepEqual(JSON.parse(child.stdout), report);
}

function gitize(root) {
  const env = { ...process.env };
  for (const key of ["GIT_DIR", "GIT_COMMON_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"])
    delete env[key];
  execFileSync("git", ["-C", root, "init", "-q", "--initial-branch=main"], { env });
  execFileSync("git", ["-C", root, "add", "."], { env });
}

module.exports = { assertParity, commandBase, dockerBase, envBase, gitize };
