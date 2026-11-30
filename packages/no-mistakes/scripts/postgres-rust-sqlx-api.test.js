const assert = require("node:assert/strict");
const { join, resolve } = require("node:path");
const test = globalThis.test || require("node:test").test;

const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = join(__dirname, "../../../test-cases/rules/postgres-no-offset/fixture/rust-sqlx");

test(
  "async check applies PostgreSQL rules to configured Rust SQLx calls",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const pending = cjs.check({ root });
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(await esm.check({ root }), report);
    const locations = report.rules
      .map(({ rule, file, line }) => [rule, file, line])
      .sort((left, right) => left[2] - right[2]);
    assert.deepEqual(locations, [
      ["postgres-explicit-columns", "src/queries.rs", 3],
      ["postgres-bounded-statements", "src/queries.rs", 4],
      ["postgres-no-offset", "src/queries.rs", 5],
      ["postgres-no-transformed-uuid-predicates", "src/queries.rs", 14],
      ["postgres-no-offset", "src/queries.rs", 19],
    ]);
    assert.ok(
      report.incomplete.some(
        ({ consumer, file }) =>
          consumer === "postgres-no-offset" &&
          resolve(root, file) === join(root, "src", "invalid.rs"),
      ),
    );
    assert.deepEqual(
      report.advisories.map(({ rule, file, line }) => [rule, file, line]),
      [["postgres-no-offset", "src/queries.rs", 10]],
    );
  },
);

test("async check recognizes SQLx macros and explicit aliases", { skip: !compiled }, async () => {
  const { check } = require("../index.js");
  const report = await check({ root: join(root, "../rust-sqlx-macros") });
  const sites = report.rules.map(({ file, line }) => `${file}:${line}`).sort();
  assert.deepEqual(sites, [
    "src/concat.rs:4",
    "src/generic-shadow.rs:8",
    "src/glob.rs:5",
    "src/queries.rs:12",
    "src/queries.rs:6",
    "src/queries.rs:7",
    "src/queries.rs:8",
    "src/scopes.rs:12",
    "src/scopes.rs:7",
    "src/self-import.rs:18",
    "src/self-import.rs:19",
    "src/self-import.rs:5",
    "src/self-import.rs:6",
    "src/self-import.rs:7",
    "src/shadow.rs:8",
    "src/simple-import.rs:5",
  ]);
  assert.deepEqual(
    report.advisories.map(({ rule, file, line }) => [rule, file, line]),
    [
      ["postgres-no-offset", "src/concat.rs", 6],
      ["postgres-no-offset", "src/queries.rs", 14],
    ],
  );
});
