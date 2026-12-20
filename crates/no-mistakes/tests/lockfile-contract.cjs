const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { copyFileSync, mkdtempSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const { test } = require("node:test");
const { isolateGitEnvironment, nativeArtifacts } = require("./common/native-artifacts.cjs");

const repository = resolve(__dirname, "../../..");

const CASES = [
  {
    scenario: "npm",
    lockfile: "package-lock.json",
    ext: "json",
    expected: [
      {
        lockfile: "package-lock.json",
        manager: "npm",
        added: ["added"],
        removed: ["removed"],
        changed: ["alpha"],
      },
    ],
  },
  {
    scenario: "swift",
    lockfile: "Package.resolved",
    ext: "json",
    expected: [
      {
        lockfile: "Package.resolved",
        manager: "swift",
        added: ["added"],
        removed: ["removed"],
        changed: ["alpha"],
      },
    ],
  },
  {
    scenario: "nuget",
    lockfile: "packages.lock.json",
    ext: "json",
    expected: [
      {
        lockfile: "packages.lock.json",
        manager: "nuget",
        added: ["net8.0:Added"],
        removed: ["net8.0:Removed"],
        changed: ["net8.0:Alpha"],
      },
    ],
  },
];

test("the CLI and Node addon expose the lockfile crate's npm, swift, and nuget diffs", async (context) => {
  isolateGitEnvironment(context);
  const { cli, addon } = nativeArtifacts();
  const root = mkdtempSync(join(tmpdir(), "nm-lockfile-contract-"));
  context.after(() => rmSync(root, { recursive: true, force: true }));

  const git = (args) => execFileSync("git", args, { cwd: root, encoding: "utf8" });
  git(["init", "--quiet"]);
  for (const entry of CASES) {
    const fixture = join(repository, `test-cases/keyed-diff/${entry.scenario}/fixture`);
    copyFileSync(join(fixture, `base.${entry.ext}`), join(root, entry.lockfile));
  }
  git(["add", "--", ...CASES.map((entry) => entry.lockfile)]);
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
    "Base lockfiles",
  ]);
  for (const entry of CASES) {
    const fixture = join(repository, `test-cases/keyed-diff/${entry.scenario}/fixture`);
    copyFileSync(join(fixture, `head.${entry.ext}`), join(root, entry.lockfile));
  }

  const nativeModule = { exports: {} };
  process.dlopen(nativeModule, addon);
  for (const { lockfile, expected } of CASES) {
    const cliOutput = execFileSync(
      cli,
      ["lockfile", "diff", "--root", root, "--base", "HEAD", "--lockfile", lockfile],
      { encoding: "utf8" },
    );
    const options = Buffer.from(JSON.stringify({ root, base: "HEAD", lockfile }));
    const napiOutput = await nativeModule.exports.lockfileDiffJson(options);
    assert.deepEqual(JSON.parse(cliOutput), expected, lockfile);
    assert.deepEqual(JSON.parse(napiOutput), expected, lockfile);
  }
});
