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

const sdk = compiled && spawnSync("dotnet", ["--version"]).status === 0;

for (const scenario of ["missing SDK", "failed imports", "clean"]) {
  test(
    `dotnet traversal diagnostics match the CLI and stay scoped in mixed batches: ${scenario}`,
    { skip: !compiled || (scenario !== "missing SDK" && !sdk), timeout: 60000 },
    async () => {
      const api = require("../index.js");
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
      const api = require("../index.js");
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
          const args = impact ? ["impact", file] : ["plan", framework, "--changed-file", file];
          if (config) args.push("--config", config);
          const child = spawnSync(cli, ["tests", ...args, "--root", root, "--format", "json"], {
            encoding: "utf8",
          });
          assert.equal(child.status, 0, child.stderr);
          const report = JSON.parse(child.stdout);
          const result = impact
            ? await api.testsImpact({ root, config, entrypoints: [file] })
            : await api.testsPlan({ root, config, framework, changedFiles: [file] });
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

for (const withoutSdk of [true, false]) {
  test(
    `test plan and impact report missing, unreadable and invalid .NET projects (${withoutSdk ? "without SDK" : "with SDK"})`,
    { skip: !compiled || (!withoutSdk && !sdk), timeout: 60000 },
    async () => {
      const api = require("../index.js");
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
            : ["plan", "dotnet", "--changed-file", file, "--config", config];
          const child = spawnSync(cli, ["tests", ...args, "--root", root, "--format", "json"], {
            encoding: "utf8",
          });
          assert.equal(child.status, 0, child.stderr);
          const report = JSON.parse(child.stdout);
          const result = impact
            ? await api.testsImpact({ root, config, entrypoints: [file] })
            : await api.testsPlan({ root, config, framework: "dotnet", changedFiles: [file] });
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
      ["value.ts", ["rain.css.js"]],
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
