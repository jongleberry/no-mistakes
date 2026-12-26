import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { test } from "node:test";
import { hasTestTargets, packageArgs } from "./rust-package-args.mts";

const script = path.join(import.meta.dirname, "rust-package-args.mts");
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

test("--integration keeps only packages with a bin or integration test target", () => {
  const metadata = () => ({
    packages: [
      { name: "lib-only", targets: [{ kind: ["lib"] }] },
      { name: "with-tests", targets: [{ kind: ["lib"] }, { kind: ["test"] }] },
      { name: "with-bin", targets: [{ kind: ["bin"] }] },
    ],
  });
  const names = '["lib-only","with-tests","with-bin"]';
  assert.deepEqual(packageArgs(names, { integration: true, metadata }), [
    "-p",
    "with-tests",
    "-p",
    "with-bin",
  ]);
  assert.deepEqual(packageArgs('["lib-only"]', { integration: true, metadata }), []);
  assert.deepEqual(packageArgs("null", { integration: true, metadata }), ["--workspace"]);
  assert.throws(() => packageArgs('["missing"]', { integration: true, metadata }), /no package/);
});

test("--has-test-targets is no when only bin or lib targets are selected", () => {
  const metadata = () => ({
    packages: [
      { name: "lib-only", targets: [{ kind: ["lib"] }] },
      { name: "with-bin", targets: [{ kind: ["bin"] }] },
      { name: "with-tests", targets: [{ kind: ["lib"] }, { kind: ["test"] }] },
    ],
  });
  assert.equal(hasTestTargets('["lib-only","with-bin"]', metadata), false);
  assert.equal(hasTestTargets('["lib-only","with-tests"]', metadata), true);
  assert.equal(hasTestTargets("null", metadata), true);
  const real = spawnSync(process.execPath, [script, "--has-test-targets"], {
    encoding: "utf8",
    env: { ...process.env, COVERAGE_PACKAGES: '["no-mistakes-lockfile"]' },
  });
  assert.equal(real.stdout, "no\n");
});

test("--integration against the real workspace drops a lib-only crate", () => {
  const result = spawnSync(process.execPath, [script, "--integration"], {
    encoding: "utf8",
    env: { ...process.env, COVERAGE_PACKAGES: '["no-mistakes-lockfile","no-mistakes"]' },
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, "-p no-mistakes\n");
});

test("--doc keeps only packages with doctest-enabled library targets", () => {
  const metadata = () => ({
    packages: [
      { name: "bin-only", targets: [{ kind: ["bin"], doctest: false }] },
      { name: "doctest-off", targets: [{ kind: ["lib"], doctest: false }] },
      { name: "with-rlib", targets: [{ kind: ["rlib"], doctest: true }] },
      { name: "with-cdylib", targets: [{ kind: ["cdylib", "rlib"], doctest: true }] },
      { name: "with-proc-macro", targets: [{ kind: ["proc-macro"], doctest: true }] },
    ],
  });
  const names = '["bin-only","doctest-off","with-rlib","with-cdylib","with-proc-macro"]';
  assert.deepEqual(packageArgs(names, { doc: true, metadata }), [
    "-p",
    "with-rlib",
    "-p",
    "with-cdylib",
    "-p",
    "with-proc-macro",
  ]);
  assert.deepEqual(packageArgs('["bin-only","doctest-off"]', { doc: true, metadata }), []);
  assert.deepEqual(packageArgs("null", { doc: true, metadata }), ["--workspace"]);
  assert.throws(() => packageArgs('["missing"]', { doc: true, metadata }), /no package/);
  assert.throws(
    () => packageArgs('["with-rlib"]', { integration: true, doc: true, metadata }),
    /Cannot combine --integration and --doc/,
  );
});

test("--doc against the real workspace selects doctest-capable workspace crates", () => {
  const result = spawnSync(process.execPath, [script, "--doc"], {
    encoding: "utf8",
    env: {
      ...process.env,
      COVERAGE_PACKAGES: '["no-mistakes-lockfile","no-mistakes-core","no-mistakes"]',
    },
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, "-p no-mistakes-lockfile -p no-mistakes-core -p no-mistakes\n");
});
