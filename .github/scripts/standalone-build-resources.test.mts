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

test("unit-test modules are split across three compile shards", () => {
  const counts = { 0: 0, 1: 0, 2: 0 };
  const shardLine =
    /^(\s*)#\[cfg\(all\(test, any\(nm_shard_all, nm_shard_(\d)(?:, nm_shard_postgres_source)?\)\)\)\]\s*$/;
  const exact = /^(\s*)#\[cfg\(test\)\]\s*$/;
  const attr = /^\s*#\[/;
  const modRe = /^(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z0-9_]+)\b/;
  const includeRe = /^include!\("([^"]+)"\)\s*;\s*$/;
  let helpers = 0;
  const files = [
    ...rustFiles(join(root, "crates/no-mistakes/src")),
    ...rustFiles(join(root, "crates/no-mistakes-invocation/src")),
    ...rustFiles(join(root, "crates/no-mistakes-postgres-sql/src")),
  ];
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
  const total = counts[0] + counts[1] + counts[2];
  // The engine compiles its moved annotation tests once with nm_shard_all.
  // The three standalone builds retain 1,171 sharded modules after #4715.
  assert.ok(total >= 1171, String(total));
  for (const id of ["0", "1", "2"]) assert.ok(counts[id] >= total * 0.2, `${id}=${counts[id]}`);
  assert.ok(helpers > 0);
  assert.ok(helpers < 300, String(helpers));
  const mainBuildRs = readFileSync(join(root, "crates/no-mistakes/build.rs"), "utf8");
  assert.match(mainBuildRs, /nm_shard_all/);
  assert.match(mainBuildRs, /NM_TEST_SHARD must be 0, 1, 2, or postgres-source/);
  const sqlBuildRs = readFileSync(join(root, "crates/no-mistakes-postgres-sql/build.rs"), "utf8");
  assert.match(sqlBuildRs, /nm_shard_all/);
  assert.match(sqlBuildRs, /NM_POSTGRES_SQL_TEST_SHARD must be postgres-source/);
  assert.doesNotMatch(sqlBuildRs, /rerun-if-env-changed=NM_TEST_SHARD/);
  for (const crateName of [
    "no-mistakes-invocation",
    "no-mistakes-postgres-engine",
    "no-mistakes-ts-analysis",
    "no-mistakes-ts-facts",
  ]) {
    const crateBuildRs = readFileSync(join(root, "crates", crateName, "build.rs"), "utf8");
    assert.match(crateBuildRs, /nm_shard_all/, crateName);
    assert.match(crateBuildRs, /rerun-if-changed=build\.rs/, crateName);
    assert.doesNotMatch(crateBuildRs, /rerun-if-env-changed=NM_TEST_SHARD/, crateName);
  }
});

test("library tests do not activate a second dependency configuration", () => {
  const dependencies = JSON.parse(
    execFileSync(
      "python3",
      [
        "-c",
        'import json, sys, tomllib; print(json.dumps(list(tomllib.load(sys.stdin.buffer)["dev-dependencies"])))',
      ],
      {
        input: readFileSync(join(root, "crates/no-mistakes/Cargo.toml")),
        encoding: "utf8",
        timeout: 10_000,
      },
    ),
  );
  assert.deepEqual(
    dependencies.filter((name) => name.startsWith("no-mistakes-")),
    [],
  );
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
