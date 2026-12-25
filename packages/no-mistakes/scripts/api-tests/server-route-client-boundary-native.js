const { assertNativeCheckParity, hasBlockingIncomplete } = require("./native-check-parity");
const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

for (const config of ["default", "opt-out", "broken"]) {
  test(
    `compiled native Rust/C#/Swift server-route-client-boundary ${config} preserves CLI, async and batched parity`,
    { skip: !addon?.endsWith(".node") },
    async () => {
      await assertNativeCheckParity({
        addon,
        staticProjects: true,
        fixtureRelativeDir: "../../../../test-cases/rules/server-route-client-boundary/native",
        configName: config,
        tempPrefix: "no-mistakes-native-boundary-parity-",
        verify(report) {
          const findings = report.rules.filter(
            (row) => row.rule === "server-route-client-boundary",
          );
          assert.deepEqual(report.warnings, []);
          const fallback = (report.incomplete || []).filter((row) => row.consumer === "dotnet");
          if (config !== "opt-out") {
            assert.equal(fallback.length, 1);
            assert.match(fallback[0].message, /executable not found.*dotnet-api\/Api\.csproj/);
          }
          if (config === "default") {
            assert.equal(report.incomplete.length, 1);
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
          return findings.length > 0 || hasBlockingIncomplete(report);
        },
      });
    },
  );
}

const { spawnSync } = require("node:child_process");
const hasDotnetSdk = addon?.endsWith(".node") && spawnSync("dotnet", ["--version"]).status === 0;

for (const staticProjects of [true, false]) {
  const mode = staticProjects ? "without SDK" : "with SDK";
  for (const [config, file, blocking] of [
    ["missing", "missing/Missing.csproj", true],
    ["unreadable", "unreadable/Unreadable.csproj", true],
    ["invalid", "invalid/Invalid.csproj", true],
    ["unrecognized", "unrecognized/Unrecognized.csproj", true],
    ["narrow-excludes", "missing/Missing.csproj", false],
    ["narrow-projects", "missing/Missing.csproj", false],
    ["narrow-include", "missing/Missing.csproj", false],
    ["clean", null, false],
    ["no-dotnet", null, false],
  ]) {
    test(
      `dotnet-unreadable-projects ${config} (${mode}) preserves CLI and async check parity`,
      { skip: !addon?.endsWith(".node") || (!staticProjects && !hasDotnetSdk) },
      async () => {
        await assertNativeCheckParity({
          addon,
          staticProjects,
          fixtureRelativeDir:
            "../../../../test-cases/rules/server-route-client-boundary/dotnet-unreadable-projects",
          configName: config,
          tempPrefix: "no-mistakes-dotnet-unreadable-parity-",
          verify(report) {
            const incomplete = report.incomplete || [];
            if (config === "no-dotnet" || (config === "clean" && !staticProjects)) {
              assert.deepEqual(incomplete, []);
              assert.deepEqual(report.rules, []);
              return false;
            }
            if (config === "clean") {
              assert.equal(incomplete.length, 1);
              assert.match(incomplete[0].message, /executable unavailable.*ledger\/Ledger\.csproj/);
              assert.deepEqual(report.rules, []);
              return true;
            }
            const entry = incomplete.find((item) => item.file?.replaceAll("\\", "/") === file);
            assert.ok(entry, `${config} (${mode}): ${JSON.stringify(incomplete)}`);
            assert.equal(entry.consumer, blocking ? "dotnet" : "dotnet-test-filter");
            if (blocking) {
              assert.ok(
                report.rules.some((row) => row.file === "billing/Routes/InvoicesController.cs"),
                `${config} (${mode}): ${JSON.stringify(report.rules)}`,
              );
            } else {
              assert.deepEqual(report.rules, []);
            }
            return report.rules.length > 0 || hasBlockingIncomplete(report);
          },
        });
      },
    );
  }
}

for (const [config, affected] of [
  ["check", "billing/Billing.csproj, ledger/Ledger.csproj"],
  ["single", "billing/Billing.csproj"],
]) {
  test(
    `dotnet-broken-build-props ${config} (without SDK) reports Directory.Build.props once with affected projects`,
    { skip: !addon?.endsWith(".node") },
    async () => {
      await assertNativeCheckParity({
        addon,
        staticProjects: true,
        fixtureRelativeDir:
          "../../../../test-cases/rules/server-route-client-boundary/dotnet-broken-build-props",
        configName: config,
        tempPrefix: "no-mistakes-dotnet-broken-props-parity-",
        verify(report) {
          const incomplete = report.incomplete || [];
          const props = incomplete.filter(
            (item) => item.file?.replaceAll("\\", "/") === "Directory.Build.props",
          );
          assert.equal(props.length, 1, JSON.stringify(incomplete));
          assert.equal(props[0].consumer, "dotnet");
          assert.ok(
            props[0].message.includes(
              "imported MSBuild file `Directory.Build.props` has invalid MSBuild XML",
            ),
            props[0].message,
          );
          assert.ok(props[0].message.includes(`(affects ${affected})`), props[0].message);
          assert.ok(
            incomplete.every(
              (item) =>
                item.file !== "billing/Billing.csproj" && item.file !== "ledger/Ledger.csproj",
            ),
            JSON.stringify(incomplete),
          );
          assert.ok(
            report.rules.some((row) => row.file === "billing/Routes/InvoicesController.cs"),
          );
          return true;
        },
      });
    },
  );
}
