import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";

const root = path.resolve(import.meta.dirname, "../..");
const script = path.join(import.meta.dirname, "rust-validation.sh");
const fixture = path.join(root, "test-cases/rust-validation/fixture/split");

function setup(t) {
  const directory = mkdtempSync(path.join(tmpdir(), "rust-validation-split-"));
  cpSync(fixture, directory, { recursive: true });
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const references = path.join(directory, "references.txt");
  return {
    references,
    run(args, env = {}) {
      return spawnSync("bash", [script, ...args], {
        cwd: directory,
        encoding: "utf8",
        timeout: 10_000,
        env: {
          ...process.env,
          PATH: `${directory}/bin${path.delimiter}${process.env.PATH}`,
          INSTA_SNAPSHOT_REFERENCES_FILE: references,
          RUST_VALIDATION_REFERENCES_FILE: references,
          RUST_VALIDATION_FIXTURE_REAL_NODE: process.execPath,
          RUST_VALIDATION_FIXTURE_METADATA: "metadata.json",
          RUST_VALIDATION_FIXTURE_STATUS: "0",
          RUST_VALIDATION_FIXTURE_SNAPSHOT_STATUS: "0",
          ...env,
        },
      });
    },
  };
}

const phases = [
  "test-integration-postgres",
  "test-integration-rules",
  "test-integration-query-plans",
  "test-integration-query-other",
  "test-integration-rest",
];
const cargoArgs = (stdout) =>
  stdout
    .split("\n")
    .filter((line) => line.startsWith("cargo:"))
    .map((line) => line.slice("cargo:".length));
const pass = (context, mode, env = {}) => {
  const result = context.run([mode], env);
  assert.equal(result.status, 0, result.stderr);
  return result;
};

for (const [mode, targets] of Object.entries({
  "test-unit": ["--lib", "--bins"],
  "test-integration-postgres": ["--test", "suite_cli_postgres"],
  "test-integration-rules": ["--test", "suite_cli_rules"],
  "test-integration-query-plans": ["--test", "suite_cli_queries", "--", "cli_test_plan_"],
  "test-integration-query-other": ["--test", "suite_cli_queries", "--", "--skip", "cli_test_plan_"],
  "test-integration-rest": ["--test", "suite"],
})) {
  test(`${mode} preserves locked workspace feature scope and exact targets`, (t) => {
    const context = setup(t);
    if (mode !== "test-unit") pass(context, "test-unit");
    assert.deepEqual(cargoArgs(pass(context, mode).stdout), [
      "test",
      "--locked",
      "--workspace",
      "--all-features",
      ...targets,
    ]);
  });
}

test("unit replaces stale references and the last phase audits the execution union once", (t) => {
  const context = setup(t);
  const unit = pass(context, "test-unit");
  assert.equal(unit.stdout.includes("audit"), false);
  assert.equal(readFileSync(context.references, "utf8"), "unit.snap\n");
  for (const mode of phases.slice(0, -1))
    assert.equal(pass(context, mode).stdout.includes("audit"), false);
  const last = pass(context, "test-integration-rest");
  assert.equal(last.stdout.split("audit\n").length, 2);
  assert.equal(
    last.stdout.split("audit\n")[1],
    "unit.snap\npostgres.snap\nrules.snap\nplans.snap\nother.snap\nrest.snap\n",
  );
  assert.equal(existsSync(context.references), false);
});

test("a source without a dedicated suite skips that phase and still audits", (t) => {
  const context = setup(t);
  const env = { RUST_VALIDATION_FIXTURE_METADATA: "metadata-without-suites.json" };
  pass(context, "test-unit", env);
  for (const mode of phases.slice(0, -1)) {
    const result = pass(context, mode, env);
    assert.deepEqual(cargoArgs(result.stdout), []);
    assert.match(result.stdout, /no integration test target/);
  }
  const last = pass(context, "test-integration-rest", env);
  assert.deepEqual(cargoArgs(last.stdout).slice(-2), ["--test", "suite"]);
  assert.equal(last.stdout.split("audit\n")[1], "unit.snap\nrest.snap\n");
});

test("a target selection failure fails the phase before Cargo tests run", (t) => {
  const context = setup(t);
  pass(context, "test-unit");
  const result = context.run(["test-integration-rest"], {
    RUST_VALIDATION_FIXTURE_METADATA: "absent.json",
  });
  assert.notEqual(result.status, 0);
  assert.equal(result.stdout, "");
  assert.equal(existsSync(context.references), false);
});

test("failed unit removes even a stale inventory and prevents integration", (t) => {
  const context = setup(t);
  const unit = context.run(["test-unit"], { RUST_VALIDATION_FIXTURE_STATUS: "17" });
  assert.equal(unit.status, 17, unit.stderr);
  assert.equal(unit.stdout.includes("audit"), false);
  assert.equal(existsSync(context.references), false);
  for (const mode of phases) {
    const integration = context.run([mode]);
    assert.equal(integration.status, 2, integration.stderr);
    assert.equal(integration.stdout, "");
  }
});

for (const [mode, failure, env, expected, audited] of [
  ...phases.map((mode) => [mode, "Cargo", { RUST_VALIDATION_FIXTURE_STATUS: "17" }, 17, false]),
  [
    "test-integration-rest",
    "snapshot audit",
    { RUST_VALIDATION_FIXTURE_SNAPSHOT_STATUS: "19" },
    19,
    true,
  ],
]) {
  test(`${mode} propagates ${failure} failure and removes references`, (t) => {
    const context = setup(t);
    pass(context, "test-unit");
    const integration = context.run([mode], env);
    assert.equal(integration.status, expected, integration.stderr);
    assert.equal(integration.stdout.includes("audit\n"), audited);
    assert.equal(existsSync(context.references), false);
  });
}

test("split modes require a path and integration requires an existing inventory before Cargo", (t) => {
  const context = setup(t);
  for (const mode of ["test-unit", ...phases]) {
    const result = context.run([mode], { RUST_VALIDATION_REFERENCES_FILE: "" });
    assert.notEqual(result.status, 0);
    assert.equal(result.stdout, "");
  }
  rmSync(context.references);
  for (const mode of phases) {
    const missing = context.run([mode]);
    assert.equal(missing.status, 2, missing.stderr);
    assert.equal(missing.stdout, "");
  }
});

test("invalid modes and extra arguments fail before Cargo", (t) => {
  const context = setup(t);
  for (const args of [
    [],
    ["unknown"],
    ["test-unit", "--release"],
    ["test-integration"],
    ["test-integration-rest", "--skip"],
  ]) {
    const result = context.run(args);
    assert.equal(result.status, 2, result.stderr);
    assert.equal(result.stdout, "");
  }
});

test("unsplit test ignores inherited inventories and audits only fresh execution", (t) => {
  const context = setup(t);
  const result = context.run(["test"]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout.split("audit\n")[1], "all.snap\n");
  assert.equal(readFileSync(context.references, "utf8"), "stale.snap\n");
});
