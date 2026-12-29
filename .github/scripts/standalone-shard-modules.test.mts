import assert from "node:assert/strict";
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { libraryShardCoverage } from "./standalone-shard-modules.mts";

const root = join(import.meta.dirname, "../..");

function inventory(srcDir) {
  return libraryShardCoverage(root, { srcDir, entry: join(srcDir, "lib.rs"), excluded: [] });
}

test("one imported test cannot hide one unlinked local test", () => {
  const fixture = join(root, "test-cases/standalone-shards/wrong-owner");
  const report = inventory(join(fixture, "src"));
  assert.equal(report.testCount, 1);
  assert.equal(report.plainTestCount, 1);
  assert.deepEqual(report.foreignTestFiles, [join(fixture, "other/src/tests.rs")]);
});

for (const entry of readdirSync(join(root, "crates"), { withFileTypes: true })) {
  if (!entry.isDirectory()) continue;
  if (
    !entry.name.startsWith("no-mistakes-rules-") &&
    !entry.name.startsWith("no-mistakes-register-") &&
    !entry.name.endsWith("-engine") &&
    !entry.name.endsWith("-rules")
  )
    continue;
  test(`${entry.name} links its own library tests`, () => {
    const report = inventory(join(root, "crates", entry.name, "src"));
    assert.deepEqual(report.unresolved, []);
    assert.deepEqual(report.incomplete, []);
    assert.deepEqual(report.droppedTests, []);
    assert.deepEqual(report.foreignTestFiles, []);
    assert.equal(report.testCount, report.plainTestCount);
  });
}
