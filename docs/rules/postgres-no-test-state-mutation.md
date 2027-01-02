# `postgres-no-test-state-mutation`

Embedded SQL is supported in JavaScript and TypeScript, and in Rust
with the configured SQLx driver at maximum effort.

## Why and when

Use this rule when PostgreSQL tests share a database or worker pool. A test that
changes schema or server state can make later tests depend on execution order.
Run migrations before the suite; keep individual tests inside the declared
schema and use a throwing injected executor to test failure handling.

## What it catches

The rule rejects these statements in executed SQL from selected tests or
selected helper files:

- `CREATE`, `ALTER`, or `DROP` of a database, schema, table, view, trigger,
  function, procedure, index, or type, including forms such as `OR REPLACE`,
  `TEMP`, `UNLOGGED`, `UNIQUE`, and `MATERIALIZED`.
- `TRUNCATE` and `ALTER SYSTEM`.
- `SET session_replication_role` and `SET LOCAL session_replication_role`.
- Calls to `pg_sleep`, including calls in nested queries.

Plan-only `EXPLAIN` and `EXPLAIN (ANALYZE false/off)` do not execute the
enclosed function call. `EXPLAIN ANALYZE` and `EXPLAIN (ANALYZE true/on)` do.

SQL printed in an assertion message, stored in a snapshot, or compared as data
(for example `pg_indexes.indexdef`) does not reach an executor and is not
reported. Ordinary DML in test setup is allowed by this rule.
PostgreSQL `ANALYZE` with a comma-separated relation list is also allowed,
including the legacy `VERBOSE` modifier and a column list on an individual
relation, as in `ANALYZE VERBOSE a, b` and `ANALYZE a(col), b`. The complete
list is parsed; malformed lists remain unanalyzable. Parenthesized `ANALYZE`
option lists, such as `ANALYZE (VERBOSE) a, b`, remain unanalyzable.

`SELECT ... INTO` is not flagged, including forms that create a new table.
The rule does not classify that statement as one of the mutations listed above.

An imported string constant passed directly to a configured executor, such as
`query(importedSql)`, is reported as unanalyzable rather than classified as a
definite mutation. This differs from an imported helper function whose literal
SQL return value can be recovered. The `unanalyzable` policy described above
controls that report.

When a query takes a table name from an imported helper, the rule can
check every possible name in a private frozen string record. Throwing on
non-string and missing keys keeps the choices finite. Returning arbitrary
text for a missing key leaves the query unproven.

## Counterexample

```ts
// tests/users.test.ts
import { query } from "@example/db";

test("rejects a missing table", async () => {
  await query("DROP TABLE users");
  await expect(loadUsers()).rejects.toThrow();
});
```

Dropping the table changes shared database state and may break later tests.

## Valid example
```ts
// tests/users.test.ts
test("handles an executor failure", async () => {
  const query = async () => {
    throw new Error("database unavailable");
  };
  await expect(loadUsers({ query })).rejects.toThrow("database unavailable");
});
```

For tests that require schema objects, create them in a migration before tests
run. For a failure case, inject a throwing executor as shown above instead of
executing DDL inside the test. Replace SQL sleeps with an awaited application
signal or a controlled test clock. Move replication-role and server-setting
setup into suite provisioning rather than changing it from an individual test.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-no-test-state-mutation.md).

## Rust SQLx

At max effort, configured Rust SQLx calls use the same prepared statement facts. Dynamic SQL cannot establish a violation.

## Literal rows shared with parameterized tests

A guarded lookup such as `const book = books.find(b => b.code === key)`
followed by `if (!book) throw new Error()` can supply a table name for a
query. A second test that reads the same literal rows with
`describe.each(books)("book", ({ code }) => check(code))` does not expose
the rows for mutation. The rule can still distinguish a read from a
`TRUNCATE` on the selected table.

A filter copies the list but shares the rows. A second test can select
cases by a destructured field and keep the result in a local constant.

```ts
const visible = books.filter(({ genre }) => !hidden.includes(genre));
it.each(visible)("read", ({ code }) => check(code));
```

The lookup still covers every original row, including rows the filter
excludes. A writer such as `it.each(visible)("change", book => save(book))`
can expose a row to mutation. The lookup then stays unproven. A known
`TRUNCATE` still produces a finding even if its table name is uncertain.
