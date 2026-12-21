const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { execFileSync } = require("node:child_process");
const { resolve } = require("node:path");

const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const cliPath = process.env.NO_MISTAKES_TEST_CLI_PATH;
const root = resolve(__dirname, "../../../../fixtures/rust-workspace-aliases");
const normalize = (path) => path.replaceAll("\\", "/");

test(
  "compiled async Node dependencies, dependents, testsImpact and analyzeProject agree on Rust workspace aliases",
  { skip: !compiled },
  async () => {
    const cjs = require("../../index.js");
    const esm = await import("../../index.mjs");

    const depOptions = {
      root,
      files: ["crates/app/src/consumer.rs"],
      relationships: ["rust"],
      depth: 1,
      projection: "paths",
    };
    const revOptions = {
      root,
      files: ["crates/core/src/entry.rs"],
      relationships: ["rust"],
      depth: 5,
    };
    const impactOptions = {
      root,
      entrypoints: ["crates/core/src/entry.rs"],
    };

    const depPromise = cjs.dependencies(depOptions);
    assert.ok(depPromise instanceof Promise);
    const deps = await depPromise;
    assert.deepEqual(await esm.dependencies(depOptions), deps);
    const depPaths = deps.files.map(normalize).sort();
    assert.deepEqual(depPaths, [
      "crates/core/src/entry.rs",
      "crates/core/src/sub.rs",
      "crates/dup-a/src/lib.rs",
      "crates/dup-b/src/lib.rs",
    ]);

    const rev = await cjs.dependents(revOptions);
    assert.deepEqual(await esm.dependents(revOptions), rev);
    const revPaths = rev.files.map((entry) => normalize(entry.path));
    assert.ok(revPaths.includes("crates/app/src/consumer.rs"));
    assert.ok(revPaths.includes("crates/app/tests/integration.rs"));
    assert.ok(!revPaths.includes("crates/excluded/src/lib.rs"));

    const impact = await cjs.testsImpact(impactOptions);
    assert.deepEqual(await esm.testsImpact(impactOptions), impact);
    const selected = impact.selectedTests.map((entry) => normalize(entry.testFile));
    assert.ok(selected.includes("crates/app/tests/integration.rs"));

    const outsideImpact = await cjs.testsImpact({
      root,
      entrypoints: ["crates/excluded/src/lib.rs"],
    });
    assert.deepEqual(outsideImpact.selectedTests, []);

    const batch = await cjs.analyzeProject({
      root,
      reports: [
        { type: "dependencies", id: "deps", ...depOptions },
        { type: "dependents", id: "rev", ...revOptions },
        { type: "testsImpact", id: "impact", entrypoints: impactOptions.entrypoints },
      ],
    });
    assert.deepEqual(batch.reports[0].result, deps);
    assert.deepEqual(batch.reports[1].result, rev);
    assert.deepEqual(batch.reports[2].result, impact);

    if (cliPath) {
      const cliDeps = JSON.parse(
        execFileSync(
          cliPath,
          [
            "dependencies",
            "--root",
            root,
            "--relationship",
            "rust",
            "--depth",
            "1",
            "--format",
            "json",
            "crates/app/src/consumer.rs",
          ],
          { encoding: "utf8" },
        ),
      );
      assert.deepEqual(cliDeps.files.map((entry) => normalize(entry.path)).sort(), depPaths);
      const cliImpact = JSON.parse(
        execFileSync(
          cliPath,
          ["tests", "impact", "--root", root, "crates/core/src/entry.rs", "--json"],
          { encoding: "utf8" },
        ),
      );
      assert.deepEqual(
        cliImpact.selected_tests.map((entry) => normalize(entry.test_file)),
        selected,
      );
    }
  },
);
