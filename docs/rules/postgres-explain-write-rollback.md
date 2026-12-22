# `postgres-explain-write-rollback`

## Why and when

`EXPLAIN ANALYZE` executes the statement it measures. A write statement run
under autocommit, inside a transaction that commits, or inside a transaction
that can exit without rolling back persists real data changes. Use this opt-in
rule for standalone PostgreSQL scripts and for JavaScript/TypeScript files that
pass SQL to configured executors.

## What it catches/requires

The rule reports an executing `EXPLAIN ANALYZE` or `EXPLAIN (ANALYZE TRUE)`
of an `INSERT`, `UPDATE`, `DELETE`, `MERGE`, data-modifying CTE, `SELECT INTO`,
or `CREATE TABLE AS` unless the code proves it is rolled back:

- In standalone `.sql` files, the statement must run in a transaction that ends
  in `ROLLBACK` (or under a read-only transaction/session setting) without
  committing.
- In JavaScript and TypeScript files, the statement must run on an executor
  that starts a transaction before it and rolls it back afterwards on every
  path (including when the query throws, such as `try` / `finally` or `try` /
  `catch` with rollback on both paths), or inside a configured
  `rollbackHelpers` callback (matched across named, default, and namespace
  imports). A `COMMIT` anywhere after the write makes it unsafe.

Plain `EXPLAIN` without `ANALYZE`, `EXPLAIN (ANALYZE false)`, and
`EXPLAIN ANALYZE` of a read-only `SELECT` stay quiet.

## Valid example

```sql
-- benchmarks/update.sql
BEGIN;
EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 42;
ROLLBACK;
```

```ts
// benchmarks/probe.ts
await client.query("BEGIN");
try {
  await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = $1", [42]);
} finally {
  await client.query("ROLLBACK");
}
```

## Counterexample

```sql
-- benchmarks/update.sql
EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 42;
```

```ts
// benchmarks/probe.ts
await write("EXPLAIN ANALYZE DELETE FROM sample_jobs");
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-explain-write-rollback.md).
