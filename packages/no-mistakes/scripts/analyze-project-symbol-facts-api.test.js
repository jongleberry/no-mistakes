const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { join } = require("node:path");

const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = join(__dirname, "../../../fixtures/napi/analyze-project-symbol-graph-only");

test(
  "compiled CJS and ESM keep visible graph-only symbol targets in mixed check batches",
  { skip: !compiled, timeout: 20_000 },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");

    for (const file of ["exported.mts", "empty.mts"]) {
      const symbolsOptions = { root, files: [file], include: "both", mode: "list" };
      const standaloneSymbols = await cjs.symbols(symbolsOptions);
      const standaloneCheck = await cjs.check({ root });
      const request = {
        root,
        reports: [
          { type: "symbols", files: [file], include: "both", mode: "list" },
          { type: "check" },
        ],
      };

      for (const api of [cjs, esm]) {
        const pending = api.analyzeProject(request);
        assert.ok(pending instanceof Promise);
        const batch = await pending;
        assert.deepEqual(
          batch.reports.map((report) => report.result),
          [standaloneSymbols, standaloneCheck],
        );
        assert.equal(
          Boolean(batch.reports[0].result.files[0].exports?.length),
          file === "exported.mts",
        );
      }
    }
  },
);

const skippedRoot = join(
  __dirname,
  "../../../test-cases/codebase-analysis/imported-skipped-files/fixture",
);
const skippedFile = "src/config.ts";

const skippedRequests = [
  ["dependents", { files: [skippedFile] }],
  ["dependencies", { files: ["src/cli.ts"] }],
  ["dependencies", { files: ["src/chain.ts"], relationships: ["import"] }],
  ["dependencies", { files: ["test/value.test.ts"], relationships: ["all"] }],
  ["flow", { target: "src/cli.ts" }],
  ["importers", { file: skippedFile }],
  ["exportsOf", { file: skippedFile }],
  ["deadExports", { file: skippedFile }],
  ["callSites", { file: skippedFile, exportName: "read" }],
];

test(
  "analyzeProject follows imports into skipped folders like the standalone reports",
  { skip: !compiled, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const expected = [];
    for (const [type, options] of skippedRequests) {
      expected.push(await api[type]({ root: skippedRoot, ...options }));
    }
    assert.ok(JSON.stringify(expected[0]).includes("src/fixtures/second.ts"));
    assert.ok(!JSON.stringify(expected[0]).includes("src/build/index.ts"));
    assert.ok(JSON.stringify(expected[0]).includes("build-output-imports-skipped"));

    // One batch, then each report alone: neither may depend on the others.
    const batches = [skippedRequests, ...skippedRequests.map((request) => [request])];
    for (const batch of batches) {
      const { reports } = await api.analyzeProject({
        root: skippedRoot,
        reports: batch.map(([type, options]) => ({ type, ...options })),
      });
      assert.deepEqual(
        reports.map((report) => report.result),
        batch.map((request) => expected[skippedRequests.indexOf(request)]),
        batch.map(([type]) => type).join(", "),
      );
    }

    // Opting in via followBuildOutput includes build-output files too.
    const enabled = await api.analyzeProject({
      root: skippedRoot,
      config: "follow-build-output.yml",
      reports: [
        { type: "dependents", files: [skippedFile] },
        { type: "dependencies", files: ["src/cli.ts"] },
        { type: "importers", file: skippedFile },
      ],
    });
    assert.ok(JSON.stringify(enabled.reports[0].result).includes("src/build/index.ts"));
    assert.ok(!JSON.stringify(enabled.reports[0].result).includes("build-output-imports-skipped"));
    assert.ok(JSON.stringify(enabled.reports[1].result).includes("src/build/index.ts"));
    assert.ok(JSON.stringify(enabled.reports[2].result).includes("src/build/index.ts"));
  },
);

const batchParityRoot = join(
  __dirname,
  "../../../fixtures/napi/analyze-project-skipped-batch-parity",
);

test(
  "analyzeProject non-admitting reports stay unchanged when batched with dependents",
  { skip: !compiled, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const dependents = { type: "dependents", files: ["src/widget.tsx"] };
    const dependentsAlone = await api.analyzeProject({
      root: batchParityRoot,
      reports: [dependents],
    });
    assert.ok(JSON.stringify(dependentsAlone.reports[0].result).includes("src/fixtures/panel.tsx"));

    for (const report of [
      { type: "rscCallers", component: "src/widget.tsx" },
      { type: "reactAnalyze", targets: ["src/page.tsx"] },
      { type: "reactCheck", targets: ["src/page.tsx"] },
      { type: "reactUsages", target: "src/widget.tsx", targets: ["src/page.tsx"] },
      { type: "symbols", files: ["src/page.tsx"], mode: "list", include: "both" },
      { type: "symbols", files: ["src/widget.tsx"], mode: "signature-impact", symbol: "read" },
    ]) {
      const alone = await api.analyzeProject({ root: batchParityRoot, reports: [report] });
      const batch = await api.analyzeProject({
        root: batchParityRoot,
        reports: [report, dependents],
      });
      assert.deepEqual(batch.reports[0].result, alone.reports[0].result, report.type);
      assert.deepEqual(batch.reports[1].result, dependentsAlone.reports[0].result, report.type);
    }
  },
);
