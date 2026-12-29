const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addon?.endsWith(".node");
const repository = join(__dirname, "../../../..");

const sdk = compiled && spawnSync("dotnet", ["--version"]).status === 0;

for (const withoutSdk of [true, false]) {
  test(
    `test plan and impact report missing, unreadable and invalid .NET projects (${withoutSdk ? "without SDK" : "with SDK"})`,
    { skip: !compiled || (!withoutSdk && !sdk), timeout: 60000 },
    async () => {
      const api = require("../../index.js");
      const cli =
        process.env.NO_MISTAKES_TEST_CLI_PATH ||
        join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
      const root = join(
        repository,
        "test-cases/rules/server-route-client-boundary/dotnet-unreadable-projects",
      );
      const config = join(root, "plan.yml");
      const file = "billing/Routes/InvoicesController.cs";
      const expectedTest = "billing/Tests/InvoicesTests.cs";
      const original = process.env.PATH;
      try {
        if (withoutSdk) process.env.PATH = "";
        for (const impact of [false, true]) {
          const args = impact
            ? ["impact", file, "--config", config]
            : [
                "plan",
                "--full-suite-threshold=off",
                "dotnet",
                "--changed-file",
                file,
                "--config",
                config,
              ];
          const child = spawnSync(cli, ["tests", ...args, "--root", root, "--format", "json"], {
            encoding: "utf8",
          });
          assert.equal(child.status, 0, child.stderr);
          const report = JSON.parse(child.stdout);
          const result = impact
            ? await api.testsImpact({ root, config, entrypoints: [file] })
            : await api.testsPlan({
                fullSuiteThreshold: "off",
                root,
                config,
                framework: "dotnet",
                changedFiles: [file],
              });
          assert.deepEqual(result.warnings, report.warnings);
          assert.deepEqual(
            result.selectedTests.map((t) => t.testFile),
            [expectedTest],
          );
          const fallback = result.warnings.filter((w) => w.type === "dotnet-msbuild-fallback");
          for (const projectFile of [
            "missing/Missing.csproj",
            "unreadable/Unreadable.csproj",
            "invalid/Invalid.csproj",
            "unrecognized/Unrecognized.csproj",
          ]) {
            assert.ok(
              fallback.some((w) => w.file === projectFile),
              `expected ${projectFile} in ${JSON.stringify(fallback)}`,
            );
          }
        }

        const owned = "billing/Tests/InvoicesTests.cs";
        const unowned = "missing/Tests/MissingTests.cs";
        const ownedCli = spawnSync(
          cli,
          ["tests", "targets", "dotnet", owned, "--root", root, "--config", config, "--json"],
          { encoding: "utf8" },
        );
        assert.equal(ownedCli.status, 0, ownedCli.stderr);
        const ownedReport = await api.testsTargets({
          root,
          config,
          framework: "dotnet",
          files: [owned],
        });
        const batchedOwned = await api.analyzeProject({
          root,
          config,
          reports: [{ type: "testsTargets", framework: "dotnet", files: [owned] }],
        });
        assert.deepEqual(batchedOwned.reports[0].result, ownedReport);
        assert.deepEqual(ownedReport.warnings, JSON.parse(ownedCli.stdout).warnings);
        assert.equal(ownedReport.tests[0].testFile, owned);
        assert.ok(ownedReport.tests[0].targets.length > 0);
        for (const projectFile of [
          "missing/Missing.csproj",
          "unreadable/Unreadable.csproj",
          "invalid/Invalid.csproj",
          "unrecognized/Unrecognized.csproj",
        ]) {
          assert.ok(ownedReport.warnings.some((w) => w.file === projectFile));
        }

        for (const files of [[unowned], [owned, unowned]]) {
          const failedCli = spawnSync(
            cli,
            ["tests", "targets", "dotnet", ...files, "--root", root, "--config", config, "--json"],
            { encoding: "utf8" },
          );
          assert.equal(failedCli.status, 2);
          await assert.rejects(
            () => api.testsTargets({ root, config, framework: "dotnet", files }),
            (err) => {
              assert.match(err.message, /`missing\/Tests\/MissingTests\.cs`/);
              assert.doesNotMatch(err.message, /not owned by a dotnet test project/);
              assert.match(err.message, /missing\/Missing\.csproj/);
              return true;
            },
          );
        }

        const impactedCli = spawnSync(
          cli,
          ["impacted-checks", file, "--root", root, "--config", config, "--format", "json"],
          { encoding: "utf8" },
        );
        assert.equal(impactedCli.status, 0, impactedCli.stderr);
        const impacted = await api.impactedChecks({ root, config, changedFiles: [file] });
        assert.deepEqual(impacted.warnings, JSON.parse(impactedCli.stdout).warnings);
        assert.ok(impacted.warnings.some((w) => w.file === "missing/Missing.csproj"));

        const why = await api.testsWhy({ root, config, test: owned, changed: file });
        assert.match(why[file][0].fallbackReason, /missing\/Missing\.csproj/);
        await assert.rejects(
          () =>
            api.testsWhy({ root, config, test: "missing/Tests/MissingTests.cs", changed: file }),
          /missing\/Missing\.csproj/,
        );
        const savedPlan = await api.testsPlan({
          fullSuiteThreshold: "off",
          root,
          config,
          framework: "dotnet",
          changedFiles: [file],
        });
        const whyFromPlan = await api.testsWhy({ root, test: owned, planJson: savedPlan });
        assert.ok(Array.isArray(whyFromPlan[file]));
        const comment = await api.testsComment({ planJson: savedPlan });
        assert.match(comment, /missing\/Missing\.csproj/);
      } finally {
        if (original === undefined) delete process.env.PATH;
        else process.env.PATH = original;
      }
    },
  );
}
