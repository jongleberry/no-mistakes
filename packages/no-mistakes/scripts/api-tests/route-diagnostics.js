const { assert, assertFixturesCompile, join, repositoryRoot, test } = require("./context");
const { spawnSync } = require("node:child_process");
const { dirname } = require("node:path");

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

// no-mistakes-timeout-reason: checks overload inference with the TypeScript compiler
test("server route diagnostics preserve array overloads", { timeout: 20_000 }, () => {
  const fixture = join(repositoryRoot, "fixtures/node-api/server-route-diagnostics/public.mts");
  assertFixturesCompile([fixture], (ts) => ({
    noEmit: true,
    strict: true,
    skipLibCheck: true,
    types: [],
    target: ts.ScriptTarget.ESNext,
    module: ts.ModuleKind.NodeNext,
    moduleResolution: ts.ModuleResolutionKind.NodeNext,
  }));
});

test(
  "server route diagnostics match CLI warnings",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const api = require("../../index.js");
    const root = join(repositoryRoot, "test-cases/codebase-analysis/django-only-mount/fixture");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const result = spawnSync(cli, ["server", "routes", "--root", root, "--format", "json"], {
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    const warnings = result.stderr.split(/\r?\n/).filter((line) => line.startsWith("warning: "));
    assert.ok(warnings.some((line) => line.includes("Unresolved Django mount")));
    const requests = [
      { type: "serverRouteList" },
      { type: "serverRouteEdges" },
      { type: "serverRouteRelated", files: ["app/child.py"] },
    ];
    const { reports } = await api.analyzeProject({
      root,
      reports: requests.map((request) => ({ ...request, includeDiagnostics: true })),
    });
    for (const [index, { type, ...scope }] of requests.entries()) {
      const rows = await api[type]({ root, ...scope });
      assert.ok(Array.isArray(rows));
      const report = await api[type]({ root, ...scope, includeDiagnostics: true });
      assert.deepEqual(report[type === "serverRouteList" ? "routes" : "edges"], rows);
      assert.deepEqual(reports[index].result, report);
      assert.deepEqual(
        report.diagnostics.map(
          ({ severity, file, line, message }) => `${severity}: ${file}:${line}: ${message}`,
        ),
        warnings,
      );
    }
  },
);
