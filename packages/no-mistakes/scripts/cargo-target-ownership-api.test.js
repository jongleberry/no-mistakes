const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = join(__dirname, "../../../fixtures/test-plan/cargo-target-ownership");

test(
  "compiled async Cargo targets use manifest ownership and reject ambiguous helpers",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const files = [
      "crates/custom/library/tests.rs",
      "tools/console/src/tests.rs",
      "crates/engine/src/bin/worker/tests.rs",
      "crates/engine/tests/smoke.rs",
      "crates/custom/harness/suite/entry.rs",
      "crates/engine/src/tests.rs",
      "crates/engine/tests/helpers/common.rs",
      "crates/custom/harness/disabled.rs",
      "crates/custom/harness/feature.rs",
      "orphan/tests/example.rs",
    ];
    const options = { root, framework: "cargo", files };
    const pending = cjs.testsTargets(options);
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(await esm.testsTargets(options), report);
    const targets = new Map(report.tests.map((row) => [row.testFile, row.targets]));
    for (const [file, manifest, name, selector] of [
      [files[0], "crates/custom/Cargo.toml", "renamed-package", ["--lib"]],
      [files[1], "tools/console/Cargo.toml", "real-console", ["--bin", "real-console"]],
      [files[2], "crates/engine/Cargo.toml", "real-engine", ["--bin", "worker"]],
      [files[3], "crates/engine/Cargo.toml", "real-engine", ["--test", "smoke"]],
      [files[4], "crates/custom/Cargo.toml", "renamed-package", ["--test", "declared-suite"]],
    ]) {
      assert.deepEqual(
        targets.get(file).map((target) => target.runnerArgs),
        [["--manifest-path", manifest, "-p", name, ...selector]],
      );
    }
    for (const file of files.slice(5)) {
      assert.deepEqual(targets.get(file), []);
      assert.ok(
        report.warnings.some(
          (warning) => warning.type === "cargo-target-unresolved" && warning.file === file,
        ),
      );
    }
    const planOptions = { root, framework: "cargo", changedFiles: files };
    const plan = await cjs.testsPlan(planOptions);
    assert.deepEqual(await esm.testsPlan(planOptions), plan);
    const batch = await cjs.analyzeProject({
      root,
      reports: [{ type: "testsPlan", framework: "cargo", changedFiles: files }],
    });
    assert.deepEqual(batch.reports[0].result, plan);
    assert.ok(plan.warnings.some((warning) => warning.type === "cargo-target-unresolved"));
    assert.ok(
      plan.executionTargets.every((target) => target.runnerArgs.includes("--manifest-path")),
    );
  },
);

test(
  "compiled async Cargo targets resolve exact library entries without widening test discovery",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const root = join(__dirname, "../../../fixtures/test-plan/cargo-inline-lib-target");
    const options = { root, framework: "cargo", files: ["src/lib.rs"] };
    const report = await cjs.testsTargets(options);
    assert.deepEqual(await esm.testsTargets(options), report);
    assert.deepEqual(
      report.tests[0].targets.map((target) => target.runnerArgs),
      [["--manifest-path", "Cargo.toml", "-p", "duskfern", "--lib"]],
    );
    const ordinaryRoot = join(
      __dirname,
      "../../../fixtures/test-plan/cargo-inline-lib-target-ordinary",
    );
    const ordinary = await cjs.testsTargets({
      root: ordinaryRoot,
      framework: "cargo",
      files: ["src/lib.rs"],
    });
    assert.equal(ordinary.tests[0].targets[0].runnerArgs.at(-1), "--lib");
    const ordinaryPlan = await cjs.testsPlan({
      fullSuiteThreshold: "off",
      root: ordinaryRoot,
      framework: "cargo",
      changedFiles: ["src/lib.rs"],
    });
    // A source without inline tests still triggers the existing package fallback.
    assert.equal(ordinaryPlan.fallbackTriggered, true);
    assert.deepEqual(
      ordinaryPlan.selectedTests.map((row) => row.testFile),
      ["src/lib.rs"],
    );

    const disabledRoot = join(
      __dirname,
      "../../../fixtures/test-plan/cargo-inline-lib-target-disabled",
    );
    const disabled = await cjs.testsTargets({
      root: disabledRoot,
      framework: "cargo",
      files: ["src/lib.rs"],
    });
    assert.deepEqual(disabled.tests[0].targets, []);
    assert.ok(disabled.warnings.some((warning) => warning.type === "cargo-target-unresolved"));

    const scopedRoot = join(__dirname, "../../../fixtures/test-plan/cargo-target-ownership");
    const scoped = await cjs.testsTargets({
      root: scopedRoot,
      config: join(scopedRoot, ".no-mistakes-scoped.yml"),
      framework: "cargo",
      files: ["crates/custom/library/entry.rs"],
    });
    assert.ok(scoped.warnings.some((warning) => warning.type === "unmatched-test"));
  },
);

test(
  "compiled async Cargo targets resolve exact binary entries without widening test discovery",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const root = join(__dirname, "../../../fixtures/test-plan/cargo-inline-bin-target");
    const options = { root, framework: "cargo", files: ["src/main.rs"] };
    const report = await cjs.testsTargets(options);
    assert.deepEqual(await esm.testsTargets(options), report);
    assert.deepEqual(
      report.tests[0].targets.map((target) => target.runnerArgs),
      [["--manifest-path", "Cargo.toml", "-p", "emberbin", "--bin", "emberbin"]],
    );

    const ordinaryRoot = join(
      __dirname,
      "../../../fixtures/test-plan/cargo-inline-bin-target-ordinary",
    );
    const ordinary = await cjs.testsTargets({
      root: ordinaryRoot,
      framework: "cargo",
      files: ["src/main.rs"],
    });
    assert.deepEqual(ordinary.tests[0].targets[0].runnerArgs.slice(-2), [
      "--bin",
      "emberbin-ordinary",
    ]);

    const disabledRoot = join(
      __dirname,
      "../../../fixtures/test-plan/cargo-inline-bin-target-disabled",
    );
    const disabled = await cjs.testsTargets({
      root: disabledRoot,
      framework: "cargo",
      files: ["src/main.rs"],
    });
    assert.deepEqual(disabled.tests[0].targets, []);
    assert.ok(disabled.warnings.some((warning) => warning.type === "cargo-target-unresolved"));

    const cleanRoot = join(__dirname, "../../../fixtures/test-plan/cargo-inline-bin-target-clean");
    const smoke = await cjs.testsTargets({
      root: cleanRoot,
      framework: "cargo",
      files: ["tests/smoke.rs"],
    });
    assert.deepEqual(smoke.tests[0].targets[0].runnerArgs.slice(-2), ["--test", "smoke"]);
  },
);

test(
  "compiled async Cargo external entries preserve declaring scopes and multiple owners",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const externalRoot = join(__dirname, "../../../fixtures/test-plan/cargo-external-targets");
    const files = [
      "shared/tests/smoke.rs",
      "shared/entry.rs",
      "b/tests/physical.rs",
      "shared/tests/disabled.rs",
      "shared/tests/feature.rs",
      "shared/tests/unrelated.rs",
    ];
    for (const [config, expected] of [
      [undefined, ["declaring-a", "declaring-b"]],
      ["a.yml", ["declaring-a"]],
      ["b.yml", ["declaring-b"]],
      ["none.yml", []],
    ]) {
      const options = {
        root: externalRoot,
        framework: "cargo",
        files,
        ...(config ? { config: join(externalRoot, config) } : {}),
      };
      const pending = cjs.testsTargets(options);
      assert.ok(pending instanceof Promise);
      const report = await pending;
      assert.deepEqual(await esm.testsTargets(options), report);
      const shared = report.tests.find((row) => row.testFile === files[0]);
      assert.deepEqual(shared?.targets.map((target) => target.project) || [], expected);
      if (expected.length) {
        assert.deepEqual(
          shared.targets.map((target) => target.runnerArgs),
          expected.map((name) => {
            const owner = name.endsWith("a") ? "a" : "b";
            return [
              "--manifest-path",
              `${owner}/Cargo.toml`,
              "-p",
              name,
              "--test",
              `${owner}-shared`,
            ];
          }),
        );
      }
      const planOptions = { fullSuiteThreshold: "off", ...options, changedFiles: files };
      delete planOptions.files;
      const plan = await cjs.testsPlan(planOptions);
      assert.deepEqual(await esm.testsPlan(planOptions), plan);
      const batch = await cjs.analyzeProject({
        root: externalRoot,
        ...(config ? { config: join(externalRoot, config) } : {}),
        reports: [
          { type: "testsPlan", fullSuiteThreshold: "off", framework: "cargo", changedFiles: files },
        ],
      });
      assert.deepEqual(batch.reports[0].result, plan);
      assert.equal(plan.fallbackTriggered, false);
      if (config === "a.yml") {
        const sourcePlan = await cjs.testsPlan({
          fullSuiteThreshold: "off",
          root: externalRoot,
          framework: "cargo",
          config: join(externalRoot, config),
          changedFiles: ["a/src/lib.rs"],
        });
        assert.equal(sourcePlan.fallbackTriggered, true);
        assert.ok(sourcePlan.selectedTests.some((test) => test.testFile === "shared/entry.rs"));
        assert.ok(
          sourcePlan.selectedTests.some((test) => test.testFile === "shared/tests/smoke.rs"),
        );
        assert.ok(sourcePlan.executionTargets.every((target) => target.project === "declaring-a"));
      }
      if (!config || config === "a.yml") {
        for (const file of files.slice(3, 5)) {
          assert.deepEqual(report.tests.find((row) => row.testFile === file).targets, []);
          assert.ok(
            report.warnings.some(
              (warning) => warning.type === "cargo-target-unresolved" && warning.file === file,
            ),
          );
        }
      }
    }
  },
);

test(
  "compiled async Cargo plans select affected targets for deleted tracked files",
  { skip: !compiled },
  async () => {
    const { execFileSync } = require("node:child_process");
    const { cpSync, mkdtempSync, rmSync } = require("node:fs");
    const { tmpdir } = require("node:os");
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const fixture = join(__dirname, "../../../fixtures/test-plan/cargo-deleted-files");
    const tempRoot = mkdtempSync(join(tmpdir(), "nm-cargo-deleted-"));
    try {
      cpSync(fixture, tempRoot, { recursive: true });
      execFileSync("git", ["-C", tempRoot, "init", "-q"]);
      execFileSync("git", ["-C", tempRoot, "config", "user.email", "test@example.invalid"]);
      execFileSync("git", ["-C", tempRoot, "config", "user.name", "Test"]);
      execFileSync("git", ["-C", tempRoot, "add", "."]);
      execFileSync("git", ["-C", tempRoot, "commit", "-q", "-m", "initial"]);

      for (const [deleted, expectedProject, expectedTarget] of [
        ["crates/meadow/src/grain.rs", "bakery", "bake"],
        ["crates/bakery/tests/common/mod.rs", "bakery", "bake"],
        ["crates/notes/src/data.txt", "notes", "check"],
      ]) {
        rmSync(join(tempRoot, deleted));
        const options = { root: tempRoot, framework: "cargo", changedFiles: [deleted] };
        const plan = await cjs.testsPlan(options);
        assert.deepEqual(await esm.testsPlan(options), plan);
        const batch = await cjs.analyzeProject({
          root: tempRoot,
          reports: [{ type: "testsPlan", framework: "cargo", changedFiles: [deleted] }],
        });
        assert.deepEqual(batch.reports[0].result, plan);
        assert.equal(plan.fallbackTriggered, true);
        assert.ok(
          plan.executionTargets.some(
            (target) =>
              target.project === expectedProject && target.runnerArgs.at(-1) === expectedTarget,
          ),
        );
        assert.ok(!plan.executionTargets.some((target) => target.project === "breeze"));
        execFileSync("git", ["-C", tempRoot, "checkout", "--", deleted]);
      }

      rmSync(join(tempRoot, "crates/notes/src/unused.txt"));
      const clean = await cjs.testsPlan({
        root: tempRoot,
        framework: "cargo",
        changedFiles: ["crates/notes/src/unused.txt"],
      });
      assert.equal(clean.fallbackTriggered, false);
      assert.deepEqual(clean.selectedTests, []);
    } finally {
      rmSync(tempRoot, { recursive: true, force: true });
    }
  },
);

test("compiled Cargo plans keep feature-gated calls", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(__dirname, "../../../test-cases/test-plan/cargo-workspace-plan/bare-feature");
  const options = {
    framework: "cargo",
    fullSuiteThreshold: "off",
    changedFiles: ["src/lib.rs"],
  };
  const plan = await api.testsPlan({ root, ...options });
  assert.equal(plan.fallbackTriggered, false);
  assert.deepEqual(
    plan.selectedTests.map((row) => row.testFile),
    ["tests/gate.rs"],
  );
  const batch = await api.analyzeProject({ root, reports: [{ type: "testsPlan", ...options }] });
  assert.deepEqual(batch.reports[0].result, plan);
});
