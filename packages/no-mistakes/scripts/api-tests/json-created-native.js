const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;

test(
  "Node loader JSON reads keep their own base and lookup kind",
  { skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node") },
  async () => {
    const api = require("../../index.js");
    const root = join(__dirname, "../../../../fixtures/napi/json-created");
    const dependencies = async (file) => {
      const result = await api.dependencies({ root, files: [file] });
      return result.files.map(({ path, via }) => [path, via]);
    };
    for (const file of ["read.js", "alias.js", "filename.cjs"]) {
      assert.deepEqual(await dependencies(file), [["package.json", ["asset"]]], file);
    }
    assert.deepEqual(await dependencies("field.js"), [["data.json", ["asset"]]]);
    assert.deepEqual(await dependencies("deferred.js"), [["data.json", ["conditional-require"]]]);
    assert.deepEqual(await dependencies("url.js"), [[join("other", "package.json"), ["asset"]]]);
    assert.deepEqual(await dependencies("directory.js"), [
      [join("other", "package.json"), ["asset"]],
    ]);
    assert.deepEqual(await dependencies("resolve.js"), [["package.json", ["require-resolve"]]]);
    for (const file of ["unknown.js", "dynamic.js", "missing.js", "shadow.js", "reassigned.js"]) {
      assert.deepEqual(await dependencies(file), [], file);
    }
    const resolution = await api.resolveCheck({ root, files: ["missing.js", "url.js"] });
    assert.deepEqual(resolution.unresolvedFiles, ["missing.js"]);
    assert.deepEqual(resolution.results[0].unresolved, ["./absent.json"]);
    const report = await api.importers({ root, file: "read.js" });
    assert.equal(report.partial, true);
    assert.deepEqual(
      report.incompleteFiles.map(({ file, reason }) => [file, reason]),
      [
        ["dynamic.js", "computed-created-require"],
        ["unknown.js", "computed-created-require"],
      ],
    );
    for (const query of [api.dependents, api.related]) {
      const result = await query({ root, files: ["package.json"], depth: 1 });
      assert.deepEqual(
        result.files.map((row) => row.path),
        ["alias.js", "filename.cjs", "read.js", "resolve.js"],
      );
    }
    for (const framework of ["vitest", "jest"]) {
      const plan = await api.testsPlan({
        fullSuiteThreshold: "off",
        root,
        framework,
        changedFiles: ["package.json"],
      });
      assert.equal(plan.fallbackTriggered, false);
      assert.ok(plan.warnings.some((warning) => warning.type === "package-manifest-no-baseline"));
      assert.deepEqual(
        plan.selectedTests.map((row) => row.testFile),
        ["read.test.ts"],
      );
    }
  },
);
