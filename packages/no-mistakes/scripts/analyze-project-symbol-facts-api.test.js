const { withSizeFixture } = require("./api-tests/size-fixture");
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

const policyRoot = join(__dirname, "../../../test-cases/codebase-analysis/source-policy/fixture");

test("source skips retain imports and mark missing callers", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const options = { file: "helper.ts", exportName: "helper" };
  const result = await api.callSites({ root: policyRoot, ...options });
  assert.equal(result.partial, true);
  assert.deepEqual(
    result.callSites.map((site) => site.file),
    ["control.ts"],
  );
  assert.deepEqual(
    result.incompleteFiles.map((gap) => gap.file),
    ["app.min.js", "large.ts", "vendor/listed.ts"],
  );
  const batch = await api.analyzeProject({
    root: policyRoot,
    reports: [{ type: "callSites", ...options }],
  });
  assert.deepEqual(batch.reports[0].result, result);
  const deps = await api.dependencies({ root: policyRoot, files: ["vendor.test.ts"] });
  assert.ok(deps.files.some((entry) => entry.path === "vendor/listed.ts"));
});

test(
  "the line sample skips packed JS and keeps generated declarations",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const { modules } = await api.analyzeTypeScriptModules({
      root: join(policyRoot, "../sample"),
      files: ["packed.js", "normal.js", "generated.d.ts"],
    });
    assert.equal(modules.length, 3);
    for (const module of modules) {
      assert.equal(module.complete, !module.fileName.endsWith("packed.js"));
    }
  },
);

test("batch source settings follow each report's config", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const files = ["large.ts"];
  const report = { type: "dependencies", files };
  const limited = await api.importUsages({ root: policyRoot, files });
  assert.deepEqual(limited.files, []);
  assert.equal(limited.warnings[0].path, "large.ts");
  assert.match(limited.warnings[0].message, /filesystem.maxFileSize/);
  const batch = await api.analyzeProject({
    root: policyRoot,
    reports: [{ ...report, config: "unlimited.yml" }, report, { type: "importUsages", files }],
  });
  assert.equal(batch.reports[0].result.files[0].path, "helper.ts");
  assert.deepEqual(batch.reports[1].result.files, []);
  assert.deepEqual(batch.reports[2].result, limited);
});

test("route diagnostics identify skipped sources", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const report = await api.serverRoutes({ root: policyRoot });
  const diagnostic = report.diagnostics.find(({ file }) => file === "large.ts");
  assert.equal(diagnostic?.severity, "warning");
  assert.match(diagnostic.message, /filesystem.maxFileSize/);
  const batch = await api.analyzeProject({
    root: policyRoot,
    reports: [{ type: "serverRoutes" }],
  });
  assert.deepEqual(batch.reports[0].result.diagnostics, report.diagnostics);
});

test(
  "complexity honors project source settings",
  { skip: !compiled },
  withSizeFixture(async (size) => {
    const api = require("../index.js");
    const limited = await api.complexity({ root: size, files: ["unlimited/bundle.ts"] });
    assert.equal(limited.filesAnalyzed, 0);
    assert.match(limited.unanalyzable[0].reason, /filesystem.maxFileSize/);
    const restored = await api.complexity({ root: join(size, "unlimited") });
    assert.deepEqual(restored.unanalyzable, []);
    assert.equal(restored.functions[0].name, "answer");
    const skipped = await api.complexity({
      root: policyRoot,
      files: ["app.min.js", "vendor/listed.ts"],
    });
    assert.match(skipped.unanalyzable[0].reason, /filesystem.skipMinified/);
    assert.match(skipped.unanalyzable[1].reason, /filesystem.skipFiles/);
  }),
);

test("standalone source readers honor listed files", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const file = "vendor/listed.ts";
  const options = { root: policyRoot, files: [file] };
  const literals = await api.stringLiterals(options);
  const calls = await api.staticCallProperties({
    ...options,
    callees: [{ name: "helper" }],
    properties: ["key"],
  });
  for (const report of [literals, calls]) {
    assert.match(report.incompleteFiles[0].message, /filesystem.skipFiles/);
  }
  const sql = await api.sqlRelations({ ...options, importSpecifier: "@example/db" });
  assert.equal(sql.unresolved[0].reason, "unreadable-file");
  assert.match(sql.unresolved[0].message, /filesystem.skipFiles/);
  const batch = await api.analyzeProject({
    root: policyRoot,
    reports: [{ type: "sqlRelations", files: [file], importSpecifier: "@example/db" }],
  });
  assert.deepEqual(batch.reports[0].result, sql);
  await assert.rejects(
    api.registryExtension({ root: policyRoot, registryFile: file }),
    /filesystem.skipFiles/,
  );
  const dynamo = await api.analyzeDynamodb({ root: policyRoot, include: [file] });
  assert.match(dynamo.files[0].parseError, /filesystem.skipFiles/);
  const rsc = await api.rscCallers({ root: policyRoot, component: "helper.ts" });
  assert.deepEqual(
    rsc.callers.map((caller) => caller.file),
    ["control.ts"],
  );
});

test(
  "external named inputs use the selected project limit",
  { skip: !compiled },
  withSizeFixture(async (size) => {
    const api = require("../index.js");
    const root = join(policyRoot, "../unlimited-external");
    const file = join(size, "unlimited/bundle.ts");
    const options = { root, files: [file] };
    const symbols = await api.symbols({ ...options, mode: "list" });
    assert.equal(symbols.files[0].exports[0].name, "answer");
    const sql = await api.sqlRelations({ ...options, importSpecifier: "@example/db" });
    assert.deepEqual(sql.unresolved, []);
    const registry = await api.registryExtension({ root, registryFile: file });
    assert.deepEqual(registry.entries, []);
  }),
);

test("effects and RSC batch reports preserve skipped evidence", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const reports = [
    { type: "effects", kind: "service", entry: "large.ts" },
    { type: "rscCallers", component: "helper.ts" },
  ];
  const batch = await api.analyzeProject({ root: policyRoot, reports });
  for (const [index, { type, ...options }] of reports.entries()) {
    const standalone = await api[type]({ root: policyRoot, ...options });
    assert.equal(standalone.partial, true);
    const gap = standalone.incompleteFiles.find(({ file }) => file === "large.ts");
    assert.match(gap.message, /filesystem.maxFileSize/);
    assert.deepEqual(batch.reports[index].result, standalone);
  }
});

test(
  "React reads filesystem fragments in standalone and batch reports",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = join(policyRoot, "../react-fragment");
    const targets = ["app/Panel.tsx"];
    const standalone = await api.reactAnalyze({ root, targets });
    const batch = await api.analyzeProject({ root, reports: [{ type: "reactAnalyze", targets }] });
    assert.deepEqual(standalone, []);
    assert.deepEqual(batch.reports[0].result, standalone);
  },
);

test("Rust symbol owners agree across async queries", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(__dirname, "../../../fixtures/rust-symbol-owners");
  const file = "src/parser.rs";
  for (const symbol of ["parse", "emit", "Printer::emit", "flush", "Reader::open", "unique"]) {
    const impact = await api.symbols({ root, files: [file], mode: "signature-impact", symbol });
    const calls = await api.callSites({ root, file, exportName: symbol });
    assert.deepEqual(impact.candidates, calls.candidates);
    assert.equal(impact.ambiguous, calls.ambiguous);
    if (symbol === "unique") {
      assert.equal(impact.candidates, undefined);
      continue;
    }
    assert.equal(impact.candidates.length, ["parse", "emit"].includes(symbol) ? 2 : 1);
    if (symbol === "Printer::emit") {
      assert.deepEqual(calls.candidates[0].references, [
        { file: "src/client.rs", line: 12, uncertain: false },
      ]);
    }
  }
});

test(
  "analyzeProject matches standalone queries for repeated and reordered roots",
  { skip: !compiled, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const project = join(
      __dirname,
      "../../../test-cases/codebase-analysis/deterministic-roots/fixture",
    );
    const files = ["b.mjs", "a.mjs", "b.mjs"];
    const selectors = files.map((file) => ({ file, symbol: file[0] }));
    const reports = [
      { type: "symbols", files },
      { type: "dependents", files },
      { type: "related", files },
      { type: "dependents", files: selectors },
      { type: "related", files: selectors },
    ];
    const batch = await api.analyzeProject({ root: project, reports });
    const expected = [];
    for (const report of reports) {
      const standalone = await api[report.type]({ root: project, files: report.files });
      const canonical = await api[report.type]({ root: project, files: report.files.slice(1) });
      assert.deepEqual(standalone, canonical);
      expected.push(standalone);
    }
    assert.deepEqual(
      batch.reports.map((report) => report.result),
      expected,
    );
  },
);

test(
  "Rust dependents and owner queries share facts in either order",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = join(__dirname, "../../../fixtures/rust-binding-paths");
    const file = "src/parser.rs";
    const deps = { type: "dependents", files: [file] };
    const calls = { type: "callSites", file, exportName: "paint" };
    const impact = { type: "symbols", files: [file], mode: "signature-impact", symbol: "paint" };
    const expected = new Map();
    for (const report of [deps, calls, impact]) {
      const { type, ...options } = report;
      expected.set(type, await api[type]({ root, ...options }));
    }
    for (const report of [calls, impact]) {
      assert.equal(expected.get(report.type).candidates[0].references[0].file, "src/screen.rs");
    }
    for (const reports of [
      [deps],
      [deps, calls, impact, deps],
      [impact, deps, calls, impact],
      [calls, deps, impact, calls],
    ]) {
      const batch = await api.analyzeProject({ root, reports });
      assert.deepEqual(
        batch.reports.map((entry) => entry.result),
        reports.map((report) => expected.get(report.type)),
      );
    }
  },
);

test("prepared symbols preserve the supported entry next to Vue", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const project = join(__dirname, "../../../test-cases/codebase-analysis/symbols-output/fixture");
  const files = ["src/Card.vue", "src/a.mts"];
  const { reports } = await api.analyzeProject({
    root: project,
    reports: [{ type: "symbols", mode: "list", files }],
  });
  const batch = reports[0].result;
  assert.deepEqual(
    batch.files.map((entry) => entry.path),
    ["src/a.mts"],
  );
  assert.equal(batch.files[0].exports[0].name, "alpha");
  const reason =
    "symbols does not support Vue single-file components (.vue). Use dependents to find importers.";
  assert.deepEqual(batch.unanalyzed, [{ file: "src/Card.vue", reason }]);
  assert.deepEqual(batch, await api.symbols({ root: project, files }));
  const impact = {
    type: "symbols",
    mode: "signature-impact",
    files: ["src/Card.vue"],
    symbol: "Card",
  };
  await assert.rejects(api.analyzeProject({ root: project, reports: [impact] }), (error) =>
    error.message.includes(`src/Card.vue: ${reason}`),
  );
});

test(
  "React render fetches agree across standalone and batched reports",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = join(
      __dirname,
      "../../../test-cases/react-traits-components/render-fetch/fixture",
    );
    const targets = ["Timing.tsx"];
    const target = "Timing.tsx#Eager";
    const analysis = await api.reactAnalyze({ root, targets });
    const usages = await api.reactUsages({ root, target });
    assert.deepEqual(analysis.find((row) => row.name === "Deferred").fetches, []);
    assert.equal(usages.target.fetches.length, 6);
    assert.deepEqual(usages.target.fetches, analysis.find((row) => row.name === "Eager").fetches);
    const batch = await api.analyzeProject({
      root,
      reports: [
        { type: "reactAnalyze", targets },
        { type: "reactUsages", target },
      ],
    });
    assert.deepEqual(batch.reports[0].result, analysis);
    assert.deepEqual(batch.reports[1].result, usages);
  },
);

test("React render fetches respect scan and target boundaries", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const fixtures = join(__dirname, "../../../test-cases/react-traits-usages");
  for (const [path, target, targets] of [
    ["outside-prepared-props/fixture/app", "../shared/Badge.tsx#Badge", ["Plain.tsx"]],
    ["recovered-target/fixture", "lib/Tag.tsx#Tag", ["src/Page.tsx"]],
    ["recovered-target/fixture", "lib/Card.js#Card", ["src/CardPage.tsx"]],
  ]) {
    const root = join(fixtures, path);
    const standalone = await api.reactUsages({ root, target, targets });
    const batch = await api.analyzeProject({
      root,
      reports: [{ type: "reactUsages", target, targets }],
    });
    assert.deepEqual(batch.reports[0].result, standalone, target);
  }
});

test("React selected render fetches", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(__dirname, "../../../test-cases/react-traits-usages/selected-fetch/fixture");
  const cases = [
    ["Components.tsx#Button", ["GET /button"]],
    ["Components.tsx#Icon", ["GET /icon"]],
    ["Components.tsx#default", ["GET /panel"]],
    ["Components.tsx#Factory", []],
    ["barrel.ts#Button", ["GET /button"]],
    ["barrel.ts#Action", ["GET /button"]],
    ["barrel.ts#default", ["GET /panel"]],
    ["index.ts#Action", ["GET /button"]],
    ["index.ts#Panel", ["GET /panel"]],
    ["barrel.ts#Missing", undefined],
    ["barrel.ts#Typo", undefined],
    ["external.ts#Public", ["GET /remote"]],
    ["conflict.ts#Button", undefined],
    ["conflict.ts#Cycle", undefined],
  ];
  const reports = cases.map(([target]) => ({ type: "reactUsages", target }));
  const batch = await api.analyzeProject({ root, reports });
  for (const [i, [target, expected]] of cases.entries()) {
    const report = await api.reactUsages({ root, target });
    assert.deepEqual(batch.reports[i].result, report);
    assert.equal(report.target.file + "#" + report.target.symbol, target);
    assert.deepEqual(
      report.target.fetches?.map((request) => request.shape),
      expected,
      target,
    );
    if (expected === undefined) {
      assert.equal(report.incompleteFiles[0].file, report.target.file);
      assert.equal(report.incompleteFiles[0].reason, "missing-facts");
    } else {
      assert.equal(report.incompleteFiles, undefined, target);
    }
  }
});
