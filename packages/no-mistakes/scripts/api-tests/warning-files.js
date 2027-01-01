const assert = require("node:assert/strict");
const { execFile, execFileSync } = require("node:child_process");
const { cp, mkdtemp, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { dirname, join } = require("node:path");
const { promisify } = require("node:util");
const test = globalThis.test || require("node:test").test;

const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addonPath?.endsWith(".node");
const repository = join(__dirname, "../../../..");
const execute = promisify(execFile);

test("PHP importer previews preserve the full explain query", { skip: !compiled }, async () => {
  const { testsPlan, impactedChecks, analyzeProject } = require("../../index.js");
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(dirname(addonPath), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
  for (const count of [2, 7]) {
    const root = await mkdtemp(join(tmpdir(), "php-importers-"));
    try {
      const fixture = join(repository, "fixtures/test-plan", `lock-imports-php-${count}`);
      await cp(fixture, root, { recursive: true });
      const lock = join(root, "composer.lock");
      await cp(lock + ".base", lock);
      const git = (...args) => execFileSync("git", ["-C", root, ...args]);
      git("init", "-q");
      git("add", ".");
      git(
        "-c",
        "user.name=Example",
        "-c",
        "user.email=example@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "base",
      );
      await cp(join(fixture, "composer.lock"), lock);
      const options = { root, base: "HEAD", changedFiles: ["composer.lock"] };
      const plan = await testsPlan({ ...options, framework: "php" });
      assert.equal(plan.fallbackTriggered, true);
      const [warning] = plan.warnings;
      assert.equal(warning.type, "package-dependency-untraceable");
      const names =
        count === 2 ? ["One", "Two"] : ["Five", "Four", "One", "Seven", "Six", "Three", "Two"];
      const files = names.map((name) => "`src/" + name + ".php`");
      assert.ok(warning.message.includes(files.slice(0, 5).join(", ")));
      assert.equal(warning.message.includes("and 2 more"), count === 7);
      for (const file of files.slice(5))
        assert.ok(!JSON.stringify(plan).includes(file.slice(1, -1)));
      const inputs = ["--root", root, "--base", "HEAD", "--changed-file", "composer.lock"];
      const command = ["tests", "plan", "php"];
      const { stdout } = await execute(cli, [...command, ...inputs, "--format", "explain"]);
      assert.ok(stdout.includes(files.join(", ")), stdout);
      if (count === 7) {
        const preview = await impactedChecks(options);
        assert.ok(preview.warnings[0].message.includes("tests plan php --format explain"));
        assert.equal(preview.warnings[0].message, warning.message);
        const full = { ...options, fullWarningFiles: true };
        const detailed = await testsPlan({ ...full, framework: "php" });
        const checks = await impactedChecks(full);
        const compact = await testsPlan({ ...full, framework: "php", format: "compact-json" });
        assert.ok(JSON.stringify(compact).includes("src/Three.php"));
        const { reports } = await analyzeProject({
          root,
          reports: ["testsPlan", "impactedChecks"].map((type) => ({
            type,
            base: "HEAD",
            changedFiles: ["composer.lock"],
            fullWarningFiles: true,
            ...(type === "testsPlan" ? { framework: "php" } : {}),
          })),
        });
        for (const { result } of reports)
          assert.ok(result.warnings[0].message.includes(files.join(", ")));
        assert.deepEqual({ ...detailed, warnings: plan.warnings }, plan);
        assert.deepEqual({ ...checks, warnings: preview.warnings }, preview);
        for (const [args, report] of [
          [command, detailed],
          [["impacted-checks"], checks],
        ]) {
          const result = await execute(cli, [
            ...args,
            ...inputs,
            "--format",
            "json",
            "--full-warning-files",
          ]);
          assert.ok(report.warnings[0].message.includes(files.join(", ")));
          assert.equal(JSON.parse(result.stdout).warnings[0].message, report.warnings[0].message);
        }
      }
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  }
});
