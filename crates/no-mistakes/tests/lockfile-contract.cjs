const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { copyFileSync, mkdtempSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const { test } = require("node:test");
const { isolateGitEnvironment, nativeArtifacts } = require("./common/native-artifacts.cjs");

const repository = resolve(__dirname, "../../..");
const fixture = join(repository, "test-cases/keyed-diff/npm/fixture");

test("the CLI and Node addon expose the lockfile crate's npm diff", async (context) => {
  isolateGitEnvironment(context);
  const { cli, addon } = nativeArtifacts();
  const root = mkdtempSync(join(tmpdir(), "nm-lockfile-contract-"));
  context.after(() => rmSync(root, { recursive: true, force: true }));

  const lockfile = "package-lock.json";
  copyFileSync(join(fixture, "base.json"), join(root, lockfile));
  const git = (args) => execFileSync("git", args, { cwd: root, encoding: "utf8" });
  git(["init", "--quiet"]);
  git(["add", "--", lockfile]);
  git([
    "-c",
    "user.name=Lockfile Test",
    "-c",
    "user.email=test@example.com",
    "-c",
    "commit.gpgSign=false",
    "-c",
    "core.hooksPath=.",
    "commit",
    "--quiet",
    "-m",
    "Base lockfile",
  ]);
  copyFileSync(join(fixture, "head.json"), join(root, lockfile));

  const nativeModule = { exports: {} };
  process.dlopen(nativeModule, addon);
  const cliOutput = execFileSync(
    cli,
    ["lockfile", "diff", "--root", root, "--base", "HEAD", "--lockfile", lockfile],
    { encoding: "utf8" },
  );
  const options = Buffer.from(JSON.stringify({ root, base: "HEAD", lockfile }));
  const napiOutput = await nativeModule.exports.lockfileDiffJson(options);

  const expected = [
    { lockfile, manager: "npm", added: ["added"], removed: ["removed"], changed: ["alpha"] },
  ];
  assert.deepEqual(JSON.parse(cliOutput), expected);
  assert.deepEqual(JSON.parse(napiOutput), expected);
});
