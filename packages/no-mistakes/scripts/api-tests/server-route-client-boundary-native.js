const assert = require("node:assert/strict");
const { normalizeCheckFailurePaths } = require("../check-policy-test-helpers");
const { spawnSync } = require("node:child_process");
const { cp, mkdtemp, realpath, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

for (const config of ["default", "opt-out", "broken"]) {
  test(
    `compiled native Rust/C#/Swift server-route-client-boundary ${config} preserves CLI, async and batched parity`,
    { skip: !addon?.endsWith(".node") },
    async () => {
      const cjs = require("../../index.js");
      const esm = await import("../../index.mjs");
      assert.equal(esm.check, cjs.check);
      assert.equal(esm.analyzeProject, cjs.analyzeProject);
      const directory = await mkdtemp(join(tmpdir(), "no-mistakes-native-boundary-parity-"));
      const project = join(directory, "project");
      try {
        await cp(
          join(__dirname, "../../../../test-cases/rules/server-route-client-boundary/native"),
          project,
          { recursive: true },
        );
        const root = await realpath(project);
        const cli =
          process.env.NO_MISTAKES_TEST_CLI_PATH ||
          join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
        const options = { root, config: join(root, `${config}.yml`) };
        const pending = cjs.check(options);
        assert.ok(pending instanceof Promise);
        const report = await pending;
        const request = { ...options, reports: [{ type: "check" }] };
        assert.deepEqual(
          normalizeCheckFailurePaths((await esm.analyzeProject(request)).reports[0].result),
          normalizeCheckFailurePaths(report),
        );
        const findings = report.rules.filter((row) => row.rule === "server-route-client-boundary");
        assert.deepEqual(report.warnings, []);
        if (config === "default") {
          assert.equal((report.incomplete || []).length, 0);
          assert.ok(findings.some((row) => row.file === "rust-api/src/routes/client.rs"));
          assert.ok(findings.some((row) => row.file === "rust-api/src/routes/ts_helper.ts"));
          assert.ok(findings.some((row) => row.file === "rust-api/src/mixed/client.rs"));
          assert.ok(findings.some((row) => row.file === "dotnet-api/Routes/OrdersClient.cs"));
          assert.ok(
            findings.some((row) => row.file === "swift-api/Sources/Api/Routes/ItemsClient.swift"),
          );
          assert.ok(
            !findings.some(
              (row) => row.file.includes("unrelated") || row.file.includes("Unrelated"),
            ),
          );
          assert.ok(!findings.some((row) => row.file.startsWith("unconfigured/")));
          assert.ok(!findings.some((row) => row.file.includes("suppressed")));
        } else if (config === "opt-out") {
          assert.deepEqual(findings, []);
          assert.equal((report.incomplete || []).length, 0);
        } else {
          const incomplete = (report.incomplete || []).filter(
            (entry) => entry.consumer === "server-route-client-boundary",
          );
          assert.equal(incomplete.length, 3, JSON.stringify(report.incomplete));
        }
        const child = spawnSync(
          cli,
          ["check", "--root", root, "--config", options.config, "--format", "json"],
          { encoding: "utf8" },
        );
        assert.equal(child.error, undefined);
        const hasFailures = findings.length > 0 || Boolean(report.incomplete?.length);
        assert.equal(child.status, hasFailures ? 1 : 0, child.stderr);
        assert.deepEqual(
          normalizeCheckFailurePaths(JSON.parse(child.stdout)),
          normalizeCheckFailurePaths(report),
        );
      } finally {
        await rm(directory, { recursive: true, force: true });
      }
    },
  );
}
