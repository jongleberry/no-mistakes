import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { compareSkillsIndexes } from "./compare-skills-index.mts";

const script = fileURLToPath(new URL("./compare-skills-index.mts", import.meta.url));
const fixture = (name: string) =>
  fileURLToPath(new URL(`../../fixtures/skills-index/${name}.json`, import.meta.url));
const run = (committed: string) =>
  spawnSync(process.execPath, [script, fixture(committed), fixture("generated")], {
    encoding: "utf8",
  });

test("skills indexes match when only the version hash differs", () => {
  const result = run("committed");
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Skills index metadata matches/);
});

test("a missing or extra skill, changed file list, or extra metadata fails", () => {
  for (const [committed, generated] of [
    ["committed", "extra-skill"],
    ["extra-skill", "generated"],
    ["stale-files", "generated"],
    ["extra-field", "generated"],
  ]) {
    assert.throws(
      () => compareSkillsIndexes(fixture(committed), fixture(generated)),
      /is out of date/,
    );
  }
});

test("a missing index fails", () => {
  const result = run("absent");
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stderr, /ENOENT/);
});
