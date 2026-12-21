const assert = require("node:assert/strict");
const { join, resolve } = require("node:path");
const test = globalThis.test || require("node:test").test;

const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const csharpRoot = join(
  __dirname,
  "../../../../test-cases/rules/postgres-no-offset/fixture/csharp-npgsql",
);
const swiftRoot = join(
  __dirname,
  "../../../../test-cases/rules/postgres-no-offset/fixture/swift-postgresnio",
);

test(
  "async check applies PostgreSQL rules to proven Npgsql commands and transactions",
  { skip: !compiled },
  async () => {
    const { check } = require("../../index.js");
    const pending = check({ root: csharpRoot });
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(
      report.rules
        .map(({ rule, file, line }) => [rule, file, line])
        .sort((a, b) => a[1].localeCompare(b[1]) || a[2] - b[2]),
      [
        ["postgres-no-offset", "src/NullTransaction.cs", 5],
        ["postgres-explicit-columns", "src/Queries.cs", 13],
        ["postgres-bounded-statements", "src/Queries.cs", 16],
        ["postgres-no-offset", "src/Queries.cs", 19],
        ["postgres-no-transformed-uuid-predicates", "src/Queries.cs", 23],
        ["postgres-no-offset", "src/Queries.cs", 32],
        ["postgres-no-offset", "src/Queries.cs", 37],
      ],
    );
    assert.ok(
      report.incomplete.some(
        ({ consumer, file }) =>
          consumer === "postgres-no-offset" &&
          resolve(csharpRoot, file) === join(csharpRoot, "src", "Invalid.cs"),
      ),
    );
    assert.deepEqual(
      report.advisories.map(({ rule, file, line }) => [rule, file, line]),
      [
        ["postgres-no-offset", "src/Queries.cs", 41],
        ["postgres-no-offset", "src/Queries.cs", 47],
        ["postgres-no-offset", "src/Queries.cs", 50],
        ["postgres-no-offset", "src/Queries.cs", 53],
        ["postgres-no-offset", "src/Queries.cs", 56],
        ["postgres-no-offset", "src/Queries.cs", 61],
        ["postgres-no-offset", "src/Shadowed.cs", 22],
      ],
    );
  },
);

test(
  "async check applies PostgreSQL rules to proven Swift PostgresNIO closures",
  { skip: !compiled },
  async () => {
    const { check } = require("../../index.js");
    const pending = check({ root: swiftRoot });
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(
      report.rules
        .map(({ rule, file, line }) => [rule, file, line])
        .sort((a, b) => a[1].localeCompare(b[1]) || a[2] - b[2]),
      [
        ["postgres-explicit-columns", "Sources/Queries.swift", 11],
        ["postgres-bounded-statements", "Sources/Queries.swift", 12],
        ["postgres-no-offset", "Sources/Queries.swift", 17],
        ["postgres-no-offset", "Sources/Queries.swift", 24],
        ["postgres-no-transformed-uuid-predicates", "Sources/Queries.swift", 26],
        ["postgres-no-offset", "Sources/Queries.swift", 33],
      ],
    );
    assert.ok(
      report.incomplete.some(
        ({ consumer, file }) =>
          consumer === "postgres-no-offset" &&
          resolve(swiftRoot, file) === join(swiftRoot, "Sources", "Invalid.swift"),
      ),
    );
    assert.deepEqual(
      report.advisories.map(({ rule, file, line }) => [rule, file, line]),
      [
        ["postgres-no-offset", "Sources/Imported.swift", 4],
        ["postgres-no-offset", "Sources/Queries.swift", 19],
        ["postgres-no-offset", "Sources/Queries.swift", 39],
        ["postgres-no-offset", "Sources/Queries.swift", 44],
        ["postgres-no-offset", "Sources/Queries.swift", 48],
        ["postgres-no-offset", "Sources/Queries.swift", 53],
        ["postgres-no-offset", "Sources/Shadowed.swift", 13],
      ],
    );
  },
);
