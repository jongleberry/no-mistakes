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

test(
  "async check separates Rust SQLx identifier origins from bound values",
  { skip: !compiled },
  async () => {
    const { check } = require("../index.js");
    const fixture = join(
      __dirname,
      "../../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/rust-sqlx",
    );
    const report = await check({ root: fixture });
    assert.deepEqual(
      report.rules
        .map(({ rule, file, line, target }) => [rule, file, line, target])
        .sort((left, right) => left[1].localeCompare(right[1]) || left[2] - right[2]),
      [
        ["postgres-no-unbounded-sql-identifier", "src/builder.rs", 8, "fixture_table"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 7, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 15, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 23, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 34, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 45, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 53, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 61, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 69, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 80, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 91, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 98, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 106, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 114, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 125, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 136, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 143, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 151, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 159, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 170, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 181, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 188, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 196, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 204, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 215, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 226, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 233, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 241, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 249, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 260, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 271, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 278, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 286, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 294, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 305, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 316, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 331, "first_table"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 331, "second_table"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 345, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 360, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 375, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 393, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 411, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 429, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 447, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 455, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 470, "table"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 496, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 509, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 518, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 526, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 534, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/parameter_copies.rs", 548, "p"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 2, "fixture_table"],
        [
          "postgres-no-unbounded-sql-identifier",
          "src/queries.rs",
          9,
          'std::env::var("FIXTURE_SCHEMA")',
        ],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 21, "caller_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 54, "caller_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 63, "caller_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 75, "fixture_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 100, "fixture_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 137, "fixture_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 143, "fixture_table"],
        [
          "postgres-no-unbounded-sql-identifier",
          "src/queries.rs",
          150,
          'std::env::var("FIXTURE_SCHEMA")',
        ],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 163, "fixture_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 174, "fixture_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 183, "fixture_table"],
        ["postgres-no-unbounded-sql-identifier", "src/queries.rs", 192, "fixture_table"],
      ],
    );
    assert.equal(
      report.rules.some(
        ({ file, line }) =>
          file === "src/queries.rs" &&
          (line === 30 ||
            line === 49 ||
            line === 132 ||
            line === 68 ||
            line === 80 ||
            line === 85 ||
            line === 90 ||
            line === 95 ||
            line === 105 ||
            line === 110),
      ),
      false,
    );
    assert.ok(
      report.incomplete.some(
        ({ consumer, file }) =>
          consumer === "postgres-no-unbounded-sql-identifier" && file.endsWith("src/invalid.rs"),
      ),
    );
    // The dynamic sort direction beside the dynamic table renders SQL that does
    // not parse: never a finding, always a could-not-analyze entry with the line.
    assert.ok(
      report.incomplete.some(
        ({ consumer, file, message }) =>
          consumer === "postgres-no-unbounded-sql-identifier" &&
          file.endsWith("src/queries.rs") &&
          message.startsWith("line 132:"),
      ),
    );
    const counter = await check({ root: join(fixture, "../rust-sqlx-counter") });
    assert.deepEqual(counter.rules, []);
    assert.deepEqual(counter.advisories, []);
  },
);

test(
  "async check proves awaited Rust SQLx transactions and query annotations",
  { skip: !compiled },
  async () => {
    const { check } = require("../index.js");
    const report = await check({
      root: join(
        __dirname,
        "../../../test-cases/rules/postgres-lock-written-rows-only/fixture/rust-sqlx-transactions",
      ),
    });
    const ruleNames = new Set(
      report.rules.flatMap(({ rule, affectedRules }) => affectedRules ?? [rule]),
    );
    assert.ok(ruleNames.has("postgres-lock-written-rows-only"));
    assert.ok(ruleNames.has("postgres-require-query-annotation"));
    const text = JSON.stringify(report);
    assert.equal(text.includes("driver.py"), false);
    assert.equal(text.includes("shadow_rows"), false);
    assert.equal(text.includes("load_item"), false);
    assert.equal(text.includes("borrowed_lock"), false);
    assert.equal(text.includes("read_item"), false);
    assert.equal(text.includes("autocommit"), false);
    assert.equal(text.includes("is not written"), true);
    assert.equal(text.includes("row key identity is unresolved"), true);
    assert.equal(text.includes("transaction membership is unresolved"), true);
    assert.equal(text.includes("must start with a /* name */ annotation"), true);
    assert.deepEqual(report.rules.find(({ line }) => line === 87).affectedRules, [
      "postgres-lock-written-rows-only",
      "postgres-require-query-annotation",
    ]);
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

test("async check limits SQLx policies to proven statements", { skip: !compiled }, async () => {
  const { check } = require("../index.js");
  const report = await check({
    root: join(
      __dirname,
      "../../../test-cases/rules/postgres-sql-statement-policy/fixture/rust-sqlx-policies",
    ),
  });
  assert.deepEqual(report.rules.map(({ rule, file, line }) => [rule, file, line]).sort(), [
    ["postgres-required-predicates", "src/queries.rs", 3],
    ["postgres-sql-statement-policy", "src/queries.rs", 2],
  ]);
});

test("async check scopes prepared SQLx consumers", { skip: !compiled }, async () => {
  const { check } = require("../index.js");
  const report = await check({
    root: join(
      __dirname,
      "../../../test-cases/rules/postgres-sql-shape-policy/fixture/rust-sqlx-consumers",
    ),
  });
  assert.deepEqual(
    report.incomplete
      .map(({ consumer, file }) => [consumer, file.endsWith("tests/invalid.rs")])
      .sort(),
    [
      ["postgres-grouping-not-aggregation", true],
      ["postgres-no-duplicate-keyed-lookups", true],
      ["postgres-no-test-state-mutation", true],
      ["postgres-sql-shape-policy", true],
    ],
  );
  const locations = (items) =>
    items
      .flatMap(({ rule, affectedRules, file, line }) =>
        (affectedRules ?? [rule]).map((id) => [id, file, line]),
      )
      .sort();
  assert.deepEqual(locations(report.rules), [
    ["postgres-no-duplicate-keyed-lookups", "tests/check.rs", 4],
    ["postgres-no-test-state-mutation", "helpers/setup.rs", 2],
    ["postgres-no-test-state-mutation", "tests/check.rs", 2],
    ["postgres-no-test-state-mutation", "tests/check.rs", 5],
    ["postgres-sql-shape-policy", "tests/check.rs", 2],
  ]);
  assert.deepEqual(locations(report.advisories), [
    ["postgres-grouping-not-aggregation", "tests/check.rs", 3],
    ["postgres-no-duplicate-keyed-lookups", "tests/check.rs", 8],
    ["postgres-no-test-state-mutation", "helpers/setup.rs", 5],
    ["postgres-no-test-state-mutation", "tests/check.rs", 8],
    ["postgres-sql-shape-policy", "tests/check.rs", 8],
  ]);
});

test("async check preserves SQLx conflict and trigger order", { skip: !compiled }, async () => {
  const { check } = require("../index.js");
  const report = await check({
    root: join(__dirname, "../../../test-cases/rules/postgres-conflict-ordering/fixture/rust-sqlx"),
  });
  assert.deepEqual(report.incomplete.map(({ consumer }) => consumer).sort(), [
    "postgres-conflict-ordering",
    "postgres-idempotent-insert",
    "postgres-json-relation-ids",
    "postgres-no-generated-column-writes",
  ]);
  assert.deepEqual(
    report.rules.map(({ rule, file, line, target }) => [rule, file, line, target]),
    [
      ["postgres-conflict-ordering", "src/input.rs", 8, undefined],
      ["postgres-conflict-ordering", "src/input.rs", 10, "missing-canonical-order"],
      ["postgres-conflict-ordering", "src/input.rs", 12, "unresolved-arbiter"],
      ["postgres-idempotent-insert", "src/input.rs", 7, "insert"],
      ["postgres-idempotent-insert", "src/input.rs", 16, "insert"],
      ["postgres-no-generated-column-writes", "src/input.rs", 3, "created_at"],
      ["postgres-no-generated-column-writes", "src/input.rs", 4, "unanalyzable"],
    ],
  );
  assert.deepEqual(report.rules[0].affectedRules, [
    "postgres-conflict-ordering",
    "postgres-idempotent-insert",
    "postgres-no-generated-column-writes",
  ]);
  assert.deepEqual(
    report.advisories.map(({ rule, file, line, target }) => [rule, file, line, target]),
    [
      ["postgres-json-relation-ids", "src/input.rs", 5, "column:orders.details"],
      ["postgres-json-relation-ids", "src/input.rs", 6, "column:missing.orders.details"],
    ],
  );
});

test(
  "async check and analyzeProject preserve SQLx schema provenance",
  { skip: !compiled },
  async () => {
    const { analyzeProject, check } = require("../index.js");
    const fixtureRoot = join(
      __dirname,
      "../../../test-cases/rules/postgres-no-generated-column-writes/fixture/rust-sqlx-provenance",
    );
    const report = await check({ root: fixtureRoot });
    const project = await analyzeProject({
      root: fixtureRoot,
      reports: [{ type: "check" }],
    });
    assert.deepEqual(project.reports[0].result, report);
    assert.deepEqual(
      report.incomplete
        .map(({ consumer, file }) => [consumer, file.endsWith("src/invalid.rs")])
        .sort(),
      [
        ["postgres-json-relation-ids", true],
        ["postgres-no-generated-column-writes", true],
      ],
    );
    assert.deepEqual(
      report.rules.map(({ rule, file, line, target }) => [rule, file, line, target]),
      [
        ["postgres-no-generated-column-writes", "src/queries.rs", 2, "created_at"],
        ["postgres-no-generated-column-writes", "src/queries.rs", 3, "unanalyzable"],
        ["postgres-no-generated-column-writes", "src/queries.rs", 4, "computed_at"],
        ["postgres-no-generated-column-writes", "src/queries.rs", 8, "unanalyzable"],
      ],
    );
    assert.deepEqual(
      report.advisories.map(({ rule, file, line, target }) => [rule, file, line, target]),
      [
        ["postgres-json-relation-ids", "src/queries.rs", 13, "column:orders.details"],
        ["postgres-json-relation-ids", "src/queries.rs", 15, "column:missing.orders.details"],
        ["postgres-json-relation-ids", "src/queries.rs", 16, "table:missing.orders"],
        ["postgres-json-relation-ids", "src/queries.rs", 18, "column:missing.orders.extra"],
      ],
    );
  },
);

test(
  "async check admits Rust SQLx lock sites to the three lock rules",
  { skip: !compiled },
  async () => {
    const { check } = require("../index.js");
    const cases = join(__dirname, "../../../test-cases/rules");
    const findings = async (rule, fixture, name) =>
      (await check({ root: join(cases, rule, "fixture", fixture) })).rules
        .filter((finding) => finding.rule === name)
        .map(({ file, line, target }) => [file, line, target])
        .sort((left, right) => left[1] - right[1] || left[0].localeCompare(right[0]));

    // Inventory: a dynamic executor is reported, a clean file is quiet.
    assert.deepEqual(
      await findings("postgres-lock-inventory", "rust-sqlx-dynamic", "postgres-lock-inventory"),
      [["src/accounts.rs", 3, "unanalyzable"]],
    );
    assert.deepEqual(
      await findings("postgres-lock-inventory", "rust-sqlx-clean", "postgres-lock-inventory"),
      [],
    );
    // Reason: reasoned sites stay quiet, bare ones are reported, wrapped layouts included.
    assert.deepEqual(await findings("postgres-lock-reason", "rust-sqlx", "postgres-lock-reason"), [
      ["src/ledger.rs", 12, "for-update"],
      ["src/ledger.rs", 15, "helper"],
    ]);
    assert.deepEqual(
      await findings("postgres-lock-reason", "rust-sqlx-wrapped", "postgres-lock-reason"),
      [
        ["src/wrapped.rs", 12, "for-update"],
        ["src/wrapped.rs", 28, "helper"],
        ["src/wrapped.rs", 43, "helper"],
        ["src/wrapped.rs", 56, "for-update"],
        ["src/wrapped.rs", 71, "helper"],
      ],
    );
    // Ordering: an unordered multi-row lock and unanalyzable files are reported.
    assert.deepEqual(
      await findings("postgres-lock-ordering", "rust-sqlx", "postgres-lock-ordering"),
      [
        ["src/invalid.rs", 1, "unanalyzable"],
        ["src/accounts.rs", 2, "lock-ordering"],
        ["src/dynamic.rs", 2, "unanalyzable"],
      ],
    );
  },
);
