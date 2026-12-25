const assert = require("node:assert/strict");
const { join, resolve } = require("node:path");
const test = globalThis.test || require("node:test").test;

const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = join(__dirname, "../../../test-cases/rules/postgres-no-offset/fixture/python-psycopg");

test(
  "async check applies PostgreSQL rules to proven Psycopg connections",
  { skip: !compiled },
  async () => {
    const { check } = require("../index.js");
    const pending = check({ root });
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(
      report.rules
        .map(({ file, line }) => [file, line])
        .sort((a, b) => a[0].localeCompare(b[0]) || a[1] - b[1]),
      [
        ["src/python312.py", 5],
        ...[4, 5, 10].map((line) => ["src/expression_bindings.py", line]),
        ...[5, 9, 17].map((line) => ["src/for_block.py", line]),
        ...[5, 9, 15].map((line) => ["src/if_block.py", line]),
        ...[6, 9, 14].map((line) => ["src/literal_bindings.py", line]),
        ...[5, 7, 15, 19, 27, 35, 43, 53, 61, 62, 73, 75, 76, 77, 80, 83].map((line) => [
          "src/statement_headers.py",
          line,
        ]),
        ...[7, 11].map((line) => ["src/match_block.py", line]),
        ...[5, 9, 13, 17, 26].map((line) => ["src/try_block.py", line]),
        ...[5, 9].map((line) => ["src/while_block.py", line]),
        ...[6, 13].map((line) => ["src/with_block.py", line]),
        ...[9, 15, 18].map((line) => ["src/write_contexts.py", line]),
        ["src/python312.py", 6],
        ...[
          7, 8, 9, 13, 22, 30, 32, 33, 42, 43, 52, 53, 54, 55, 56, 57, 58, 61, 62, 63, 64, 65, 66,
          67, 68, 69, 78, 89, 90, 100, 101, 104,
        ].map((line) => ["src/queries.py", line]),
      ].sort((a, b) => a[0].localeCompare(b[0]) || a[1] - b[1]),
    );
    assert.ok(
      report.incomplete.some(
        ({ consumer, file }) =>
          consumer === "postgres-no-offset" &&
          resolve(root, file) === join(root, "src", "invalid.py"),
      ),
    );
    assert.deepEqual(
      report.advisories
        .map(({ rule, file, line }) => [rule, file, line])
        .sort((a, b) => a[1].localeCompare(b[1])),
      [["postgres-no-offset", "src/queries.py", 12]],
    );
  },
);

test(
  "async check applies PostgreSQL rules to proven Psycopg2 cursors",
  { skip: !compiled },
  async () => {
    const { check } = require("../index.js");
    const psycopg2Root = join(
      __dirname,
      "../../../test-cases/rules/postgres-no-offset/fixture/python-psycopg2",
    );
    const pending = check({ root: psycopg2Root });
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(
      report.rules
        .map(({ rule, file, line }) => [rule, file, line])
        .sort((a, b) => a[1].localeCompare(b[1]) || a[2] - b[2] || a[0].localeCompare(b[0])),
      [
        ["postgres-explicit-columns", "src/queries.py", 7],
        ["postgres-bounded-statements", "src/queries.py", 8],
        ["postgres-no-offset", "src/queries.py", 9],
        ["postgres-no-transformed-uuid-predicates", "src/queries.py", 11],
        ["postgres-no-offset", "src/queries.py", 13],
        ["postgres-no-offset", "src/queries.py", 14],
        ["postgres-no-offset", "src/queries.py", 15],
        ["postgres-no-offset", "src/queries.py", 16],
        ["postgres-no-offset", "src/queries.py", 18],
        ["postgres-bounded-statements", "src/queries.py", 19],
        ["postgres-no-offset", "src/queries.py", 19],
        ["postgres-no-offset", "src/queries.py", 29],
        ["postgres-no-offset", "src/queries.py", 31],
        ["postgres-no-offset", "src/queries.py", 38],
        ["postgres-no-offset", "src/queries.py", 39],
      ],
    );
    assert.ok(
      report.incomplete.some(
        ({ consumer, file }) =>
          consumer === "postgres-no-offset" &&
          resolve(psycopg2Root, file) === join(psycopg2Root, "src", "invalid.py"),
      ),
    );
    assert.deepEqual(
      report.advisories
        .map(({ rule, file, line }) => [rule, file, line])
        .sort((a, b) => a[2] - b[2]),
      [17, 20, 21].map((line) => ["postgres-no-offset", "src/queries.py", line]),
    );

    const executeOnly = await check({
      root: psycopg2Root,
      config: join(psycopg2Root, "execute-only.yml"),
    });
    assert.deepEqual(
      executeOnly.rules.map(({ file, line }) => [file, line]).sort((a, b) => a[1] - b[1]),
      [9, 18, 29, 31, 38, 39].map((line) => ["src/queries.py", line]),
    );

    const psycopgOnly = await check({
      root: psycopg2Root,
      config: join(psycopg2Root, "psycopg-only.yml"),
    });
    assert.deepEqual(
      psycopgOnly.rules.map(({ file, line }) => [file, line]),
      [["src/controls.py", 51]],
    );
  },
);
