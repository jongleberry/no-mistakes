import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { addedEntries, readEntries, readRenames, run } from "./test-correspondence-baseline.mts";
import { readWorkflow } from "./workflow-contract.mts";

const fixture = resolve(import.meta.dirname, "../../test-cases/rules/test-correspondence/baseline");
const rewordedFixture = resolve(
  import.meta.dirname,
  "../../test-cases/rules/test-correspondence/baseline-reworded",
);
const load = (file) => readEntries(readFileSync(resolve(fixture, file), "utf8"));
const loadReworded = (file) => readEntries(readFileSync(resolve(rewordedFixture, file), "utf8"));

test("test correspondence baseline permits deleting resolved findings", () => {
  assert.deepEqual(addedEntries(load("resolved.json"), load("existing.json")), []);
});

test("versioned test correspondence baseline matches legacy entries and rejects growth", () => {
  const legacy = loadReworded("legacy.json");
  const versioned = loadReworded("baseline.json");
  assert.deepEqual(addedEntries(versioned, legacy), []);
  assert.deepEqual(addedEntries(versioned, versioned), []);
  const stale = loadReworded("stale.json");
  assert.deepEqual(addedEntries(stale, versioned), stale.slice(1));
  const renamed = [{ file: "existing.test.mts", check: "test-location", target: null }];
  assert.deepEqual(
    addedEntries(renamed, versioned, new Map([["existing.test.ts", "existing.test.mts"]])),
    [],
  );
  assert.deepEqual(addedEntries(renamed, versioned), renamed);
});

test("versioned test correspondence baseline rejects unsupported version or unknown check id", () => {
  assert.throws(
    () => loadReworded("invalid-version.json"),
    /unsupported test correspondence baseline version/,
  );
  assert.throws(() => loadReworded("invalid-entry.json"), /known check id/);
  assert.throws(() => loadReworded("positional-entry.json"), /must be an object/);
  assert.throws(() => readEntries("42"), /must contain a versioned object or array/);
  assert.throws(
    () => readEntries(JSON.stringify({ version: 1, entries: [], extra: true })),
    /unexpected test correspondence baseline field: extra/,
  );
  assert.throws(
    () => readEntries(JSON.stringify({ version: 1, entries: "nope" })),
    /entries must be an array/,
  );
  assert.throws(
    () =>
      readEntries(
        JSON.stringify({
          version: 1,
          entries: [{ file: "a.test.ts", check: "test-location", extra: 1 }],
        }),
      ),
    /unexpected test correspondence baseline entry field: extra/,
  );
  assert.throws(
    () => readEntries(JSON.stringify([["a.test.ts", 42, null]])),
    /must be \[file, message, target\]/,
  );
});

test("legacy baseline entries map every known diagnostic kind to its versioned check id", () => {
  const legacy = readEntries(
    JSON.stringify([
      ["a.rs", "a.rs: inline test module must use its parent module", null],
      ["b.test.ts", "b.test.ts: test must use its corresponding source module", "b.ts"],
      ["c.rs", "c.rs: source has no corresponding test", null],
      [
        "d/Cargo.toml",
        "d/Cargo.toml: could not parse Cargo.toml, so its crate is not checked",
        "unanalyzable",
      ],
      ["e.rs", "e.rs: could not parse Rust test correspondence source", "unanalyzable"],
      ["f.test.ts", "f.test.ts: could not analyze test subject: syntax error", "unanalyzable"],
      [
        "g.test.ts",
        "g.test.ts: test subject lives in another package; move the test to pkg",
        "pkg/g.ts",
      ],
      ["h.test.ts", "unprefixed historical message", null],
    ]),
  );
  const versioned = readEntries(
    JSON.stringify({
      version: 1,
      entries: [
        { file: "a.rs", check: "inline-subject" },
        { file: "b.test.ts", check: "test-subject", target: "b.ts" },
        { file: "c.rs", check: "source-location", target: null },
        { file: "d/Cargo.toml", check: "manifest-parse-failure", target: "unanalyzable" },
        { file: "e.rs", check: "source-parse-failure", target: "unanalyzable" },
        { file: "f.test.ts", check: "subject-parse-failure", target: "unanalyzable" },
        { file: "g.test.ts", check: "foreign-subject", target: "pkg/g.ts" },
      ],
    }),
  );
  assert.deepEqual(addedEntries(versioned, legacy), []);
  assert.deepEqual(
    addedEntries(
      [{ file: "b.test.mts", check: "test-subject", target: "b.mts" }],
      [{ file: "b.test.ts", check: "test-subject", target: "b.ts" }],
      new Map([
        ["b.test.ts", "b.test.mts"],
        ["b.ts", "b.mts"],
      ]),
    ),
    [],
  );
});

test("test correspondence baseline rejects new and duplicated entries", () => {
  const existing = load("existing.json");
  const expanded = load("expanded.json");
  assert.deepEqual(addedEntries(expanded, existing), expanded.slice(1));
});

test("test correspondence baseline permits renamed entries without allowing new violations", () => {
  const existing = load("existing.json");
  const [file, message, target] = existing[0];
  const renamedFile = file.replace(/\.[^.]+$/, ".mts");
  const renamedTarget = target === null ? null : target.replace(/\.[^.]+$/, ".mts");
  const renamed = [[renamedFile, message.replaceAll(file, renamedFile), renamedTarget]];
  const renames = new Map([[file, renamedFile]]);
  if (target !== null && renamedTarget !== null) renames.set(target, renamedTarget);
  assert.deepEqual(addedEntries(renamed, existing, renames), []);
  assert.deepEqual(addedEntries(renamed, existing), renamed);
});

test("readRenames detects git renames and run accepts renamed baseline entries", (t) => {
  const work = mkdtempSync(join(tmpdir(), "tc-baseline-"));
  t.after(() => rmSync(work, { recursive: true, force: true }));
  const git = (...args) =>
    execFileSync("git", args, {
      cwd: work,
      encoding: "utf8",
      env: {
        ...process.env,
        GIT_AUTHOR_NAME: "test",
        GIT_AUTHOR_EMAIL: "test@example.com",
        GIT_COMMITTER_NAME: "test",
        GIT_COMMITTER_EMAIL: "test@example.com",
      },
    });
  git("init", "-q");
  writeFileSync(join(work, "a.test.cjs"), "export const x = 1;\n");
  writeFileSync(
    join(work, ".test-correspondence-baseline.json"),
    JSON.stringify([["a.test.cjs", "a.test.cjs: missing", null]]),
  );
  git("add", ".");
  git("commit", "-q", "-m", "base");
  const baseSha = git("rev-parse", "HEAD").trim();
  git("mv", "a.test.cjs", "a.test.mts");
  writeFileSync(
    join(work, ".test-correspondence-baseline.json"),
    JSON.stringify([["a.test.mts", "a.test.mts: missing", null]]),
  );
  const prevCwd = process.cwd();
  process.chdir(work);
  try {
    assert.deepEqual(readRenames(baseSha), new Map([["a.test.cjs", "a.test.mts"]]));
    run("");
    run(baseSha);
    writeFileSync(
      join(work, ".test-correspondence-baseline.json"),
      JSON.stringify([
        ["a.test.mts", "a.test.mts: missing", null],
        ["b.test.mts", "b.test.mts: missing", null],
      ]),
    );
    assert.throws(() => run(baseSha), /grew by 1 entries/);
  } finally {
    process.chdir(prevCwd);
  }
});

test("AST analysis compares the correspondence baseline to the PR, merge group, or pre-push commit", () => {
  const workflow = readWorkflow(resolve(import.meta.dirname, "../workflows/ci.yml"));
  const step = workflow.jobs["ast-analysis"].steps.find(
    ({ name }) => name === "Verify test correspondence baseline",
  );
  assert.ok(step);
  assert.match(step.env.BASE_SHA, /github\.event\.pull_request\.base\.sha/);
  assert.match(step.env.BASE_SHA, /github\.event\.merge_group\.base_sha/);
  assert.match(step.env.BASE_SHA, /steps\.fixture-baseline\.outputs\.base-sha/);
  const resolver = workflow.jobs["ast-analysis"].steps.find(({ id }) => id === "fixture-baseline");
  assert.equal(
    resolver.env.BASE_SHA,
    "${{ github.event.pull_request.base.sha || github.event.merge_group.base_sha || github.event.before }}",
  );
  assert.match(resolver.run, /printf 'base-sha=%s\\n' "\$BASE_SHA" >> "\$GITHUB_OUTPUT"/);
  assert.match(step.run, /node \.github\/scripts\/test-correspondence-baseline\.mts "\$BASE_SHA"/);
});

test("the repository correspondence check has an explicit deadline within its CI step budget", () => {
  const workflow = readWorkflow(resolve(import.meta.dirname, "../workflows/ci.yml"));
  const check = workflow.jobs["ast-analysis"].steps.find(
    ({ name }) => name === "Run no-mistakes check",
  );
  assert.ok(check);
  const deadline = Number(check.run.match(/--timeout (\d+)/)?.[1]);
  assert.ok(deadline > 30);
  assert.ok(deadline < check["timeout-minutes"] * 60);
});
