const assert = require("node:assert/strict");
const { execFileSync, spawnSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;

const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addon?.endsWith(".node");
const repository = join(__dirname, "../../..");
const fixture = (...parts) => join(repository, "test-cases", ...parts, "fixture");
const snapshot = JSON.parse(
  readFileSync(join(__dirname, "snapshots/graph-report-api.snap"), "utf8"),
);

test(
  "compiled Playwright methods return the declared graph report shapes",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = fixture("nextjs-coverage", "with-fetches");
    const coverage = await api.playwrightCheck({ root });
    const { edges } = await api.playwrightEdges({ root });
    const related = await api.playwrightRelated({ root, files: ["app/page.tsx"] });
    const inventory = await api.playwrightTests({ root });
    assert.deepEqual(
      {
        summary: coverage.summary,
        route: coverage.routes[0],
        fetch: coverage.fetchApis[0],
        fetchEdge: edges.find((edge) => edge.kind === "fetch"),
        routeEdge: edges.find((edge) => edge.kind === "route" && edge.describePath?.length),
        related,
        test: inventory.tests.find((entry) => entry.describePath?.length),
      },
      snapshot.playwright,
    );
  },
);

test(
  "compiled server route list and report expose the same route rows",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = fixture("codebase-analysis", "routes/good");
    const rows = await api.serverRouteList({ root });
    assert.deepEqual(rows, snapshot.serverRoutes);
    assert.deepEqual((await api.serverRoutes({ root })).routes, snapshot.serverRoutes);
  },
);

test(
  "compiled Playwright check applies conditional and skipped test flags",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = fixture("nextjs-coverage", "skipped-tests");
    const defaults = await api.playwrightCheck({ root });
    const assertConditional = await api.playwrightCheck({ root, assertConditionalTests: true });
    const allowSkipped = await api.playwrightCheck({ root, allowSkippedTests: true });
    const coverage = (report) =>
      Object.fromEntries(report.routes.map(({ route, covered }) => [route, covered]));
    assert.deepEqual(
      [defaults, assertConditional, allowSkipped].map(coverage),
      snapshot.skipPolicies,
    );
  },
);

test("compiled Playwright check selects the same app as the CLI", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = fixture("codebase-analysis", "graph-multi-frontend-apps");
  const app = "control-web";
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
  const report = await api.playwrightCheck({ root, app });
  const cliReport = JSON.parse(
    execFileSync(cli, ["playwright", "check", "--root", root, "--app", app, "--json"], {
      encoding: "utf8",
    }),
  );
  assert.deepEqual(report.routes, cliReport.routes);
  assert.deepEqual(report.routes, snapshot.appRoutes);
  assert.deepEqual(report.selectors, snapshot.appSelectors);
});

test(
  "compiled dataPw honors the attribute, scan root, and section options",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const options = { root: fixture("codebase-analysis", "data-pw"), value: "search-bar" };
    assert.deepEqual(
      {
        attributes: await api.dataPw({ ...options, attributes: ["data-testid"] }),
        scan: await api.dataPw({ ...options, scan: ["other"] }),
        testOnly: await api.dataPw({ ...options, include: "test" }),
      },
      snapshot.dataPw,
    );
  },
);

test(
  "async graph reports name the Markdown page they could not read",
  { skip: !compiled, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const pages = await api.dependents({
      root: join(repository, "test-cases/codebase-analysis/markdown-unread/fixture"),
      files: ["docs/setup.md"],
    });
    assert.deepEqual(
      pages.diagnostics.map(({ kind, file }) => [kind, file.replaceAll("\\", "/")]),
      [["unreadable-markdown", "docs/broken.md"]],
    );
  },
);

test(
  "async Go dependents preserve method-set evidence and parse diagnostics",
  { skip: !compiled, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const root = join(repository, "fixtures/lang-frontends/go-interfaces");
    const pending = api.dependents({
      root,
      files: ["app/contract/read.go"],
      relationships: ["go"],
      depth: 1,
    });
    assert.equal(typeof pending.then, "function");
    const report = await pending;
    assert.deepEqual(
      report.files.map((file) => file.path),
      ["app/ink/mark.go", "app/ink/pen.go"],
    );
    for (const file of report.files) {
      assert.ok(file.via.includes("go-implements"));
    }
    assert.equal(report.diagnostics[0].kind, "unanalyzable-go-source");
    assert.equal(report.diagnostics[0].file.replaceAll("\\", "/"), "app/controls/broken.go");
  },
);

test("composed tRPC dependencies agree with the CLI", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = fixture("codebase-analysis", "trpc-composed");
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
  const pending = api.dependencies({ root, files: ["src/client.ts"], relationships: ["trpc"] });
  assert.ok(pending instanceof Promise);
  const report = await pending;
  const cliReport = JSON.parse(
    execFileSync(
      cli,
      [
        "dependencies",
        "--root",
        root,
        "src/client.ts",
        "--relationship",
        "trpc",
        "--format",
        "json",
      ],
      { encoding: "utf8" },
    ),
  );
  assert.deepEqual(report.files, cliReport.files);
  assert.deepEqual(report.files, snapshot.trpc);
});

test("mounted server paths and HTTP calls agree with CLI", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = fixture("codebase-analysis", "routes/mounted");
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
  const read = (command) =>
    JSON.parse(
      execFileSync(cli, ["server", command, "--root", root, "--format", "json"], {
        encoding: "utf8",
      }),
    );
  const report = await api.serverRoutes({ root });
  assert.deepEqual(report.routes, read("routes"));
  assert.deepEqual(await api.serverRouteEdges({ root }), read("edges"));
  assert.deepEqual({ routes: report.routes, edges: report.edges }, snapshot.mounted);
  assert.equal(report.diagnostics[0].file, "backend/routes.ts");
});

test(
  "malformed Directory.Build.props without SDK is reported once with affected projects across Node APIs",
  { skip: !compiled, timeout: 60000 },
  async () => {
    const api = require("../index.js");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const root = join(
      repository,
      "test-cases/rules/server-route-client-boundary/dotnet-broken-build-props",
    );
    const config = join(root, "plan.yml");
    const changed = "billing/Routes/InvoicesController.cs";
    const testFile = "billing/Tests/InvoicesTests.cs";
    const original = process.env.PATH;
    try {
      process.env.PATH = "";
      for (const [cliArgs, runApi] of [
        [
          ["tests", "targets", "dotnet", testFile, "--config", config],
          () => api.testsTargets({ root, config, framework: "dotnet", files: [testFile] }),
        ],
        [
          ["tests", "plan", "dotnet", "--changed-file", changed, "--config", config],
          () => api.testsPlan({ root, config, framework: "dotnet", changedFiles: [changed] }),
        ],
        [
          ["tests", "impact", changed, "--config", config],
          () => api.testsImpact({ root, config, entrypoints: [changed] }),
        ],
        [
          ["impacted-checks", changed, "--config", config],
          () => api.impactedChecks({ root, config, changedFiles: [changed] }),
        ],
      ]) {
        const child = spawnSync(cli, [...cliArgs, "--root", root, "--format", "json"], {
          encoding: "utf8",
        });
        assert.equal(child.status, 0, child.stderr);
        const result = await runApi();
        assert.deepEqual(result.warnings, JSON.parse(child.stdout).warnings);
        const props = result.warnings.filter((w) => w.file === "Directory.Build.props");
        assert.equal(props.length, 1, JSON.stringify(result.warnings));
        assert.match(
          props[0].message,
          /imported MSBuild file `Directory\.Build\.props` has invalid MSBuild XML.*\(affects billing\/Billing\.csproj, ledger\/Ledger\.csproj\)/,
        );
        // Projects get no load failure of their own; plans still note them as incomplete.
        assert.ok(
          result.warnings.every(
            (w) => w.type !== "dotnet-msbuild-fallback" || !w.file.endsWith(".csproj"),
          ),
        );
      }
    } finally {
      if (original === undefined) delete process.env.PATH;
      else process.env.PATH = original;
    }
  },
);

test(
  "testsWhy applies .NET load failures only to tests a failed project could own",
  { skip: !compiled, timeout: 60000 },
  async () => {
    const api = require("../index.js");
    const root = join(repository, "test-cases/rules/server-route-client-boundary/dotnet-mixed-why");
    const planJson = JSON.parse(readFileSync(join(root, "plans/live.json"), "utf8"));
    const changed = "web/bar.ts";
    const original = process.env.PATH;
    try {
      process.env.PATH = "";
      for (const plan of [{}, { planJson }]) {
        const why = (testFile, changedFile = changed) =>
          api.testsWhy({ root, test: testFile, changed: changedFile, ...plan });
        const noPath = await why("web/foo.test.ts");
        assert.deepEqual(Object.values(noPath).flat(), []);
        const [step] = (await why("web/bar.test.ts"))[changed];
        assert.equal(step.fallbackReason, undefined);
        const cargo = await why("crates/ledger/tests/balance.rs", "crates/ledger/src/lib.rs");
        assert.deepEqual(Object.values(cargo).flat(), []);
        for (const testFile of [
          "broken/Tests/BrokenTests.cs",
          "healthy/Tests/HealthyTests.cs",
          "broken/widget.test.ts",
          "shared/linked.test.ts",
        ]) {
          await assert.rejects(() => why(testFile), /\.NET project\(s\) failed to load/);
        }
      }
    } finally {
      if (original === undefined) delete process.env.PATH;
      else process.env.PATH = original;
    }
  },
);

test("compiled Playwright reports agree on imported visits", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(repository, "test-cases/playwright/tern-visits");
  const { routes } = await api.playwrightCheck({ root });
  const { edges } = await api.playwrightEdges({ root });
  const { tests } = await api.playwrightTests({ root });
  const check = await api.check({ root });
  assert.equal(routes.length, 8);
  assert.equal(edges.length, 14);
  assert.equal(tests.length, 11);
  assert.deepEqual(tests.find((t) => t.name === "changed during options").routes, ["/stored"]);
  assert.deepEqual(tests.find((t) => t.name === "tour").routes, ["/field", "/stored"]);
  assert.deepEqual(tests.find((t) => t.name === "partial").routes, ["/stored"]);
  for (const { route, covered } of routes) {
    const expected = route !== "/uncertain";
    assert.equal(covered, expected, route);
    assert.equal(
      edges.some((e) => e.route === route),
      expected,
      route,
    );
    assert.equal(
      tests.some((t) => t.routes.includes(route)),
      expected,
      route,
    );
    const related = await api.playwrightRelated({ root, files: [`app${route}/page.tsx`] });
    assert.deepEqual(related.tests, expected ? ["e2e/visits.spec.ts"] : []);
  }
  assert.deepEqual(
    check.rules.filter((r) => r.file.startsWith("app/")).map((r) => r.target),
    ["/uncertain"],
  );
  assert.ok(check.rules.some((r) => r.message.includes("unanalyzable")));
});

test(
  "bundler imports append an omitted source extension only after literal resolution misses",
  { skip: !compiled },
  async () => {
    const { dependencies } = require("../index.js");
    const root = join(__dirname, "../../../fixtures/codebase-analysis/bundler-suffix");
    for (const [file, expected] of [
      ["main.ts", ["dew.css.js", "flow.scss.js", "twig.tsx.js"]],
      ["literal.ts", ["real.tsx"]],
      ["types.ts", ["rain.css.d.ts"]],
      ["value.ts", ["rain.css.d.ts", "rain.css.js"]],
      ["implicit/entry.ts", ["dew.css.js"]],
      ["birch/barrel.mts", ["dew.css.js"]],
      ["elm/barrel.mts", ["dew.css.js"]],
      ["willow/barrel.mts", ["dew.css.js"]],
      ["oak/barrel.mts", []],
      ["esm/entry.mts", []],
    ]) {
      const result = await dependencies({ root, files: [file], depth: 1 });
      assert.deepEqual(result.files.map(({ path }) => path).sort(), expected);
    }
  },
);

test("bundler queries use the nearest or forced resolution mode", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(repository, "fixtures/codebase-analysis/bundler-suffix");
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
  const files = [
    "barrel.ts",
    "birch/barrel.mts",
    "elm/barrel.mts",
    "willow/barrel.mts",
    "fern/barrel.mts",
    "implicit/entry.ts",
    "oak/barrel.mts",
    "reed/barrel.mts",
  ];
  const batch = await api.resolveCheck({ root, files });
  assert.deepEqual(batch.unresolvedFiles, ["oak/barrel.mts", "reed/barrel.mts"]);
  const aggregate = await api.analyzeProject({
    root,
    reports: [
      {
        type: "dependencies",
        id: "closure",
        files,
        relationships: ["import-static", "import-dynamic", "import-type", "workspace"],
        depth: 1,
        projection: "paths",
      },
      { type: "resolveCheckDependencies", dependencyReportIds: ["closure"] },
    ],
  });
  const prepared = aggregate.reports[1].result;
  for (const row of batch.results) {
    assert.deepEqual(
      prepared.results.find((entry) => entry.file === row.file),
      row,
    );
  }
  for (const [file, tsconfig, expected] of [
    ["barrel.ts", undefined, "dew.css.js"],
    ["birch/barrel.mts", undefined, "dew.css.js"],
    ["elm/barrel.mts", undefined, "dew.css.js"],
    ["willow/barrel.mts", undefined, "dew.css.js"],
    ["fern/barrel.mts", undefined, "dew.css.js"],
    ["oak/barrel.mts", undefined, undefined],
    ["reed/barrel.mts", undefined, undefined],
    ["fern/barrel.mts", "reed/tsconfig.json", undefined],
    ["reed/barrel.mts", "tsconfig.json", "dew.css.js"],
  ]) {
    const options = { root, file, tsconfig };
    const exports = await api.exportsOf(options);
    const report = await api.resolveCheck(options);
    assert.equal(exports.exports[0].resolved, expected);
    assert.equal(report.allResolve, Boolean(expected));
    assert.equal(report.imports[0].resolved, expected);
    for (const [command, result] of [
      ["exports-of", exports],
      ["resolve-check", report],
    ]) {
      const args = [command, "--root", root, "--json", file];
      if (tsconfig) args.push("--tsconfig", tsconfig);
      const run = spawnSync(cli, args, { encoding: "utf8" });
      assert.equal(run.status, command === "resolve-check" && !expected ? 1 : 0, run.stderr);
      assert.deepEqual(JSON.parse(run.stdout), result);
    }
  }
});

require("./api-tests/dotnet-plan-reports");

test("local Express installers supply HTTP and route edges", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = fixture("codebase-analysis", "express-parameters");
  for (const [file, relationship] of [
    ["call.ts", "http"],
    ["client.ts", "route"],
  ]) {
    const report = await api.dependencies({ root, files: [file], relationships: [relationship] });
    assert.deepEqual(report.files, [{ path: "routes.ts", depth: 1, via: [relationship] }]);
    assert.deepEqual(report.diagnostics, []);
  }
});
