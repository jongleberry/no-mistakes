const assert = require("node:assert/strict");
const { cp, mkdtemp, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;

const root = join(__dirname, "../../../../test-cases/component-imports");
const skip = !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test("component imports reach Vitest and count detached script importers", { skip }, async () => {
  const { analyzeProject, deadExports, testsPlan } = require("../../index.js");
  const report = await deadExports({ root, file: "pigment.ts" });
  assert.equal(report.partial, false);
  assert.deepEqual(
    report.results.map(({ name, importerCount }) => [name, importerCount]),
    [
      ["tint", 1],
      ["unused", 1],
    ],
  );
  const batch = await analyzeProject({
    root,
    reports: [
      { type: "deadExports", file: "pigment.ts" },
      { type: "testsPlan", framework: "vitest", changedFiles: ["pigment.ts"] },
    ],
  });
  assert.deepEqual(batch.reports[0].result, report);
  assert.deepEqual(batch.reports[1].result.selectedTests[0].reasons[0].path, [
    "pigment.ts",
    "Swatch.vue",
    "Panel.vue",
    "Cabinet.svelte",
    "Display.astro",
    "display.test.ts",
  ]);
  const ignored = await testsPlan({
    root,
    framework: "vitest",
    changedFiles: ["ignored.css", "ignored.html"],
  });
  assert.deepEqual(ignored.selectedTests, []);
  assert.equal(ignored.fallbackTriggered, false);
  for (const [file, expected] of [
    ["pigment.ts", "display.test.ts"],
    ["Panel.vue", "display.test.ts"],
    ["frame.html", "frame.test.ts"],
    ["border.scss", "frame.test.ts"],
    ["shade.css", "frame.test.ts"],
  ]) {
    const plan = await testsPlan({ root, framework: "vitest", changedFiles: [file] });
    assert.deepEqual(
      plan.selectedTests.map(({ testFile }) => testFile),
      [expected],
      file,
    );
    assert.equal(plan.fallbackTriggered, false);
  }
});

test(
  "unsupported scripts and builder resources leave reverse results partial",
  { skip },
  async () => {
    const {
      analyzeProject,
      deadExports,
      dependencies,
      dependents,
      testsPlan,
    } = require("../../index.js");
    const gapsRoot = join(root, "../component-gaps");
    const report = await deadExports({ root: gapsRoot, file: "sample.ts" });
    assert.equal(report.partial, true);
    assert.deepEqual(report.incompleteFiles.map(({ file }) => file).sort(), [
      "Sketch.vue",
      "entry.ts",
    ]);
    assert.ok(
      report.incompleteFiles.every(({ reason }) => reason === "component-resource-gap"),
      JSON.stringify(report.incompleteFiles),
    );
    const gapsPlan = await testsPlan({
      root: gapsRoot,
      framework: "vitest",
      changedFiles: ["sample.ts"],
    });
    const warned = gapsPlan.warnings.map(({ file }) => file).sort();
    assert.ok(warned.includes("Sketch.vue") && warned.includes("entry.ts"), `${warned}`);

    const gapsDeps = await dependents({ root: gapsRoot, files: ["sample.ts"] });
    const gapsBatched = await analyzeProject({
      root: gapsRoot,
      reports: [
        { type: "dependents", files: ["sample.ts"] },
        { type: "callSites", file: "sample.ts", exportName: "sample" },
      ],
    });
    assert.deepEqual(gapsBatched.reports[0].result, gapsDeps);
    assert.ok(
      gapsDeps.diagnostics?.some((d) => d.file?.endsWith("Sketch.vue")),
      `expected dependents on component-gaps to report Sketch.vue gap: ${JSON.stringify(gapsDeps)}`,
    );
    const callSitesReport = gapsBatched.reports[1].result;
    assert.equal(callSitesReport.partial, true);
    assert.deepEqual(callSitesReport.incompleteFiles.map(({ file }) => file).sort(), [
      "Sketch.vue",
      "entry.ts",
    ]);
    assert.ok(
      callSitesReport.incompleteFiles.every(({ reason }) => reason === "component-resource-gap"),
      JSON.stringify(callSitesReport.incompleteFiles),
    );

    const { check } = require("../../index.js");
    const forbiddenRoot = join(root, "../component-forbidden-dep");
    const checkReport = await check({
      root: forbiddenRoot,
      config: join(forbiddenRoot, ".no-mistakes.yml"),
    });
    assert.ok(
      checkReport.rules?.some(
        (f) => f.rule === "forbidden-dependencies" && f.target === "src/secret.ts",
      ),
      `expected forbidden-dependencies finding through Panel.vue: ${JSON.stringify(checkReport)}`,
    );

    const swatchDeps = await dependencies({
      root,
      files: ["Swatch.vue"],
      relationships: ["import"],
    });
    assert.ok(
      swatchDeps.files?.some((e) => e.path === "pigment.ts"),
      `expected dependencies Swatch.vue --relationship import to include pigment.ts: ${JSON.stringify(swatchDeps)}`,
    );

    const directDeps = await dependents({ root, files: ["pigment.ts"] });
    const batchedDeps = await analyzeProject({
      root,
      reports: [{ type: "dependents", files: ["pigment.ts"] }],
    });
    assert.deepEqual(batchedDeps.reports[0].result, directDeps);
  },
);

test(
  "missing auto-import declarations warn in Node plans, checks and dead exports",
  { skip },
  async () => {
    const { testsPlan, impactedChecks, deadExports } = require("../../index.js");
    const directory = await mkdtemp(join(tmpdir(), "auto-import-declarations-"));
    const fixture = join(__dirname, "../../../../fixtures/gitignore/auto-import-declarations");
    try {
      await cp(fixture, directory, { recursive: true });
      await cp(join(fixture, ".gitignore.fixture"), join(directory, ".gitignore"));
      const options = { root: directory, changedFiles: ["web/src/helpers.ts"] };
      const plan = await testsPlan({ ...options, framework: "vitest" });
      assert.equal(plan.fallbackTriggered, false);
      assert.deepEqual(
        plan.selectedTests.map((t) => t.testFile),
        ["web/src/page.test.ts"],
      );
      const checks = await impactedChecks(options);
      assert.deepEqual(checks.checks[0].files, ["web/src/page.test.ts"]);
      for (const report of [plan, checks]) {
        const warnings = report.warnings.filter((item) => item.type === "auto-import-declaration");
        assert.equal(warnings.length, 2);
        const missing = warnings.find((item) => item.file === "web/.nuxt/imports.d.ts");
        assert.match(missing.message, /nuxt prepare.*may be incomplete/);
        assert.ok(warnings.some((item) => item.message.includes("missing source ../src/gone")));
      }
      const dead = await deadExports({ root: directory, file: "web/src/helpers.ts" });
      assert.equal(dead.partial, true);
      assert.deepEqual(
        dead.results.map((r) => [r.name, r.referenced, r.importerCount]),
        [
          ["label", true, 2],
          ["unused", false, 0],
          ["format", true, 1],
          ["UnusedType", false, 0],
          ["other", true, 1],
        ],
      );
      assert.deepEqual(
        dead.incompleteFiles.map(({ file, reason }) => [file, reason]),
        [
          ["web/.nuxt/imports.d.ts", "auto-import-declaration"],
          ["web/generated/imports.d.ts", "auto-import-declaration"],
        ],
      );
      assert.match(dead.incompleteFiles[0].message, /nuxt prepare/);
      const disabled = await testsPlan({
        ...options,
        framework: "vitest",
        config: join(directory, "disabled.yml"),
      });
      assert.deepEqual(disabled.selectedTests, []);
      assert.deepEqual(disabled.warnings, []);
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  },
);
