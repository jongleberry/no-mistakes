const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addon?.endsWith(".node");
const repository = join(__dirname, "../../../..");

const sdk = compiled && spawnSync("dotnet", ["--version"]).status === 0;

for (const scenario of ["missing SDK", "failed imports", "clean"]) {
  test(
    `dotnet traversal diagnostics match the CLI and stay scoped in mixed batches: ${scenario}`,
    { skip: !compiled || (scenario !== "missing SDK" && !sdk), timeout: 60000 },
    async () => {
      const api = require("../../index.js");
      const cli =
        process.env.NO_MISTAKES_TEST_CLI_PATH ||
        join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
      const clean = scenario === "clean";
      const root = join(
        repository,
        "test-cases/dependencies/dotnet-evaluation",
        clean ? "clean" : "broken",
      );
      const source = clean ? "Ledger.cs" : "Invoice/Invoice.cs";
      const reports = [
        { type: "dependencies", files: [source], relationships: ["dotnet"] },
        { type: "dependents", files: [source + "proj"], relationships: ["dotnet"] },
      ];
      if (!clean) {
        reports.unshift({ type: "dependencies", files: ["bill.ts"], relationships: ["import"] });
        reports.push({ type: "dependents", files: ["total.ts"], relationships: ["import"] });
      }
      const original = process.env.PATH;
      try {
        if (scenario === "missing SDK") process.env.PATH = "";
        const batch = await api.analyzeProject({ root, reports, jobs: 2 });
        for (const [index, { type, files, relationships }] of reports.entries()) {
          const result = await api[type]({ root, files, relationships });
          const child = spawnSync(
            cli,
            [
              type,
              "--root",
              root,
              ...files,
              "--relationship",
              ...relationships,
              "--format",
              "json",
            ],
            { encoding: "utf8" },
          );
          assert.equal(child.status, 0, child.stderr);
          assert.deepEqual(result, JSON.parse(child.stdout));
          assert.deepEqual(batch.reports[index].result, result);
          assert.equal(result.files.length, 1);
          const warnings = result.diagnostics;
          if (clean || relationships[0] === "import") {
            assert.deepEqual(warnings, []);
            assert.doesNotMatch(child.stderr, /static project analysis/);
            continue;
          }
          assert.equal(warnings.length, scenario === "missing SDK" ? 1 : 2);
          for (const warning of warnings) {
            assert.equal(warning.kind, "dotnet-msbuild-fallback");
            assert.match(warning.detail, /using static project analysis/);
            assert.ok(child.stderr.includes(warning.detail));
          }
          if (scenario === "missing SDK") {
            assert.match(warnings[0].detail, /executable unavailable.*Invoice.*Receipt/);
          } else {
            for (const [i, name] of ["Invoice", "Receipt"].entries()) {
              assert.equal(warnings[i].file.replaceAll("\\", "/"), `${name}/${name}.csproj`);
              assert.ok(warnings[i].detail.includes(`${name}.props`));
            }
          }
        }
      } finally {
        if (original === undefined) delete process.env.PATH;
        else process.env.PATH = original;
      }
    },
  );
}

for (const scenario of ["missing SDK", "failed imports", "clean", "TypeScript"]) {
  const needsSdk = scenario === "failed imports" || scenario === "clean";
  test(
    `test plan and impact MSBuild warnings agree with the CLI: ${scenario}`,
    { skip: !compiled || (needsSdk && !sdk), timeout: 60000 },
    async () => {
      const api = require("../../index.js");
      const cli =
        process.env.NO_MISTAKES_TEST_CLI_PATH ||
        join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
      const clean = scenario === "clean";
      const ts = scenario === "TypeScript";
      const root = join(
        repository,
        "test-cases/dependencies/dotnet-evaluation",
        clean ? "clean" : "broken",
      );
      const file = clean ? "Ledger.cs" : ts ? "bill.ts" : "Invoice/Invoice.cs";
      const framework = ts ? "vitest" : "dotnet";
      const original = process.env.PATH;
      try {
        if (!needsSdk) process.env.PATH = "";
        for (const impact of [false, true]) {
          const config =
            clean || (ts && !impact) ? undefined : join(root, ts ? "typescript.yml" : "plan.yml");
          const args = impact
            ? ["impact", file]
            : ["plan", "--full-suite-threshold=off", framework, "--changed-file", file];
          if (config) args.push("--config", config);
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
                framework,
                changedFiles: [file],
              });
          assert.deepEqual(result.warnings, report.warnings);
          assert.deepEqual(
            result.selectedTests.map((t) => t.testFile),
            report.selected_tests.map((t) => t.test_file),
          );
          assert.equal(result.fallbackTriggered, false);
          assert.equal(report.fallback_triggered, false);
          const warnings = result.warnings.filter((w) => w.type === "dotnet-msbuild-fallback");
          if (ts || clean) {
            assert.deepEqual(warnings, []);
          } else {
            assert.equal(result.selectedTests[0].testFile, file);
            if (needsSdk) {
              assert.equal(warnings.length, 2);
              for (const name of ["Invoice", "Receipt"]) {
                const warning = warnings.find((w) => w.file === `${name}/${name}.csproj`);
                assert.match(warning.message, /MSB4019.*using static project analysis/);
                assert.ok(warning.message.includes(`${name}.props`));
              }
            } else {
              assert.equal(warnings.length, 1);
              assert.match(warnings[0].message, /executable unavailable.*Invoice.*Receipt/);
            }
          }
        }
      } finally {
        if (original === undefined) delete process.env.PATH;
        else process.env.PATH = original;
      }
    },
  );
}

require("./dotnet-project-reports");
