import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { libraryShardCoverage } from "./standalone-shard-modules.mts";

const root = join(import.meta.dirname, "../..");

function rustFiles(dir, out = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) rustFiles(full, out);
    else if (entry.name.endsWith(".rs")) out.push(full);
  }
  return out;
}

function countModules(files, counts) {
  const shardLine =
    /^(\s*)#\[cfg\(all\(test, any\(nm_shard_all, nm_shard_(\d)(?:, nm_shard_postgres_source)?\)\)\)\]\s*$/;
  const exact = /^(\s*)#\[cfg\(test\)\]\s*$/;
  const attr = /^\s*#\[/;
  const modRe = /^(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z0-9_]+)\b/;
  const includeRe = /^include!\("([^"]+)"\)\s*;\s*$/;
  let helpers = 0;
  for (const file of files) {
    const lines = readFileSync(file, "utf8").split("\n");
    for (let index = 0; index < lines.length; index += 1) {
      const sharded = lines[index].match(shardLine);
      if (sharded) {
        assert.ok(sharded[2] === "0" || sharded[2] === "1" || sharded[2] === "2", file);
        counts[sharded[2]] += 1;
        continue;
      }
      if (!exact.test(lines[index])) continue;
      let cursor = index + 1;
      while (cursor < lines.length && (lines[cursor].trim() === "" || attr.test(lines[cursor])))
        cursor += 1;
      const target = (lines[cursor] ?? "").trim();
      const mod = target.match(modRe);
      const include = target.match(includeRe);
      const governs =
        (mod && (mod[1] === "tests" || mod[1].endsWith("_tests"))) ||
        (include && include[1].endsWith("tests.rs"));
      if (governs) helpers += 1;
    }
  }
  assert.ok(helpers > 0);
  assert.ok(helpers < 300, String(helpers));
}

test("unit-test modules are split across three compile shards", () => {
  const counts = { 0: 0, 1: 0, 2: 0 };
  const splitCrates = [
    "no-mistakes-postgres-engine",
    "no-mistakes-ts-analysis",
    "no-mistakes-ts-facts",
  ];
  // Count shard attributes across crate moves, including crates built with nm_shard_all.
  // Check plain #[cfg(test)] helpers separately to preserve the original helper limit.
  countModules(
    [
      ...rustFiles(join(root, "crates/no-mistakes/src")),
      ...rustFiles(join(root, "crates/no-mistakes-cli/src")),
      ...rustFiles(join(root, "crates/no-mistakes-invocation/src")),
      ...rustFiles(join(root, "crates/no-mistakes-postgres-sql/src")),
    ],
    counts,
  );
  countModules(
    splitCrates.flatMap((name) => rustFiles(join(root, "crates", name, "src"))),
    counts,
  );
  const total = counts[0] + counts[1] + counts[2];
  // 87 PostgreSQL check-analysis test modules moved to plain #[cfg(test)] in no-mistakes-register-postgres.
  assert.ok(total > 1100, String(total));
  for (const id of ["0", "1", "2"]) assert.ok(counts[id] >= total * 0.2, `${id}=${counts[id]}`);
  for (const crate of ["no-mistakes", "no-mistakes-cli"]) {
    const mainBuildRs = readFileSync(join(root, "crates", crate, "build.rs"), "utf8");
    assert.match(mainBuildRs, /nm_shard_all/);
    assert.match(mainBuildRs, /NM_TEST_SHARD must be 0, 1, 2, or postgres-source/);
  }
  const sqlBuildRs = readFileSync(join(root, "crates/no-mistakes-postgres-sql/build.rs"), "utf8");
  assert.match(sqlBuildRs, /nm_shard_all/);
  assert.match(sqlBuildRs, /NM_POSTGRES_SQL_TEST_SHARD must be postgres-source/);
  assert.doesNotMatch(sqlBuildRs, /rerun-if-env-changed=NM_TEST_SHARD/);
  for (const crateName of ["no-mistakes-invocation", ...splitCrates]) {
    const crateBuildRs = readFileSync(join(root, "crates", crateName, "build.rs"), "utf8");
    assert.match(crateBuildRs, /nm_shard_all/, crateName);
    assert.match(crateBuildRs, /rerun-if-changed=build\.rs/, crateName);
    assert.doesNotMatch(crateBuildRs, /rerun-if-env-changed=NM_TEST_SHARD/, crateName);
  }
});

test("library tests do not activate a second dependency configuration", () => {
  const manifest = (crate) =>
    JSON.parse(
      execFileSync(
        "python3",
        ["-c", "import json, sys, tomllib; print(json.dumps(tomllib.load(sys.stdin.buffer)))"],
        {
          input: readFileSync(join(root, "crates", crate, "Cargo.toml")),
          encoding: "utf8",
          timeout: 10_000,
        },
      ),
    );
  const core = manifest("no-mistakes");
  const cli = manifest("no-mistakes-cli");
  const registerOps = manifest("no-mistakes-register-ops");
  const registeredRules = [
    "no-mistakes-rules-actions",
    "no-mistakes-rules-queues",
    "no-mistakes-rules-tsconfig-gate",
  ];
  // Only the registration layer above core links the registered rules, including in test builds.
  assert.equal(core.dependencies["no-mistakes-register-ops"], undefined);
  assert.equal(core["dev-dependencies"]["no-mistakes-register-ops"], undefined);
  assert.deepEqual(cli.dependencies["no-mistakes-register-ops"], { workspace: true });
  for (const name of registeredRules) {
    assert.equal(core.dependencies[name], undefined);
    assert.equal(core["dev-dependencies"][name], undefined);
    assert.deepEqual(registerOps.dependencies[name], { workspace: true });
  }
  const dependencies = Object.keys(core["dev-dependencies"]);
  assert.deepEqual(dependencies.filter((name) => name.startsWith("no-mistakes-")).sort(), []);
  assert.ok(!dependencies.includes("assert_cmd"), "assert_cmd enables additional regex features");
  assert.ok(!dependencies.includes("predicates"), "CLI tests should use std::process::Command");
});

test("nested test modules inherit the parent shard", () => {
  const report = libraryShardCoverage(root);
  assert.deepEqual(report.unresolved, []);
  assert.deepEqual(
    report.nested.map((item) => `${item.file}:${item.line}:${item.name}`),
    [],
  );
  assert.deepEqual(
    report.droppedTests.map((item) => `${item.file}:${item.line}:${item.name}`),
    [],
  );
  assert.deepEqual(report.incomplete, []);
  assert.equal(report.testCount, report.plainTestCount);
  assert.ok(report.testCount > 10000, String(report.testCount));
});

test("a char literal before a sharded test module stays visible to the lock", () => {
  const fixture = join(root, "test-cases/standalone-shards/char-literal");
  const report = libraryShardCoverage(fixture, {
    entry: join(fixture, "src/lib.rs"),
    srcDir: join(fixture, "src"),
  });
  assert.deepEqual(report.incomplete, []);
  assert.deepEqual(report.unresolved, []);
  assert.deepEqual(
    report.nested.map((item) => `${item.name}:${item.shard}:${item.parentShards.join(",")}`),
    ["child:0:2"],
  );
  assert.deepEqual(
    report.droppedTests.map((item) => item.name),
    ["child_test"],
  );
  assert.equal(report.testCount, 1);
  assert.equal(report.plainTestCount, 1);
});
