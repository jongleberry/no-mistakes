const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const { test } = require("node:test");
const { packageArgs } = require("./rust-package-args.cjs");

const script = path.join(__dirname, "rust-package-args.cjs");
const run = (packages) =>
  spawnSync(process.execPath, [script], {
    encoding: "utf8",
    env: { ...process.env, COVERAGE_PACKAGES: packages },
  });

test("null or unset selects the whole workspace", () => {
  assert.deepEqual(packageArgs("null"), ["--workspace"]);
  assert.deepEqual(packageArgs(undefined), ["--workspace"]);
  assert.equal(run("null").stdout, "--workspace\n");
});

test("a package list becomes -p arguments", () => {
  assert.deepEqual(packageArgs('["no-mistakes","no-mistakes-napi"]'), [
    "-p",
    "no-mistakes",
    "-p",
    "no-mistakes-napi",
  ]);
  assert.equal(run('["no-mistakes-lockfile"]').stdout, "-p no-mistakes-lockfile\n");
});

test("empty lists and option-shaped names are rejected", () => {
  for (const value of ["[]", '["--workspace"]', '["a b"]', '{"a":1}']) {
    assert.notEqual(run(value).status, 0, value);
  }
});
