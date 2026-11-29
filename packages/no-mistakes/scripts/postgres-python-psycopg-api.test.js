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
        ["src/python312.py", 6],
        ...[
          7, 8, 9, 13, 22, 30, 32, 33, 42, 43, 52, 53, 54, 55, 56, 57, 58, 61, 62, 63, 64, 65, 66,
          67, 68, 69, 78, 89, 90, 100, 101, 104,
        ].map((line) => ["src/queries.py", line]),
      ],
    );
    assert.ok(
      report.incomplete.some(
        ({ consumer, file }) =>
          consumer === "postgres-no-offset" &&
          resolve(root, file) === join(root, "src", "invalid.py"),
      ),
    );
    assert.deepEqual(
      report.advisories.map(({ rule, file, line }) => [rule, file, line]),
      [["postgres-no-offset", "src/queries.py", 12]],
    );
  },
);
