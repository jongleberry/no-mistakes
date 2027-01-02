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
  imports, including tsconfig path aliases, barrel re-exports, and package
  sources). A `COMMIT` anywhere after the write makes it unsafe.
- A handle returned by a configured `transactionFactories` call is already in
  a transaction, so no SQL `BEGIN` is needed. The write is accepted when every
  path from it ends in the handle's `rollback()`, `ROLLBACK` SQL on the handle
  or on its configured client, or a disposal configured to roll back.

A factory is named by module and export, not by function name, because a
project's transaction wrapper is the one place that proves the handle started a
transaction. A handle that is passed on, returned, stored or captured by another
function can be committed out of sight, so it proves nothing. A factory that
is not configured proves nothing either.

Plain `EXPLAIN` without `ANALYZE`, `EXPLAIN (ANALYZE false)`, and
`EXPLAIN ANALYZE` of a read-only `SELECT` stay quiet. A plain `EXPLAIN` runs
nothing, so it also stays quiet when a part of the query is unknown.

A query that cannot be read is said to be unread, so that a clean run does not
hide a plan that was never checked. Each statement of it is judged by its own
start, and each branch of a `? :`, `??`, `||` or `&&` is a start of its own: one
branch that is read does not stand for one that is not. In an item after the
first of an array join, a `&&` left side is a guard, so only its right side is
query text. A `;` that only ends a fully read statement starts no unread one
when no more text can follow. The query stays quiet when every known start is
another statement, because most queries are not plans. A `{ text, values }`
query is checked like the same text passed plainly. A query that cannot be
parsed is reported only when `EXPLAIN` can start one of its statements: the word
in a comment, a string or a name is not a plan. A `DO` block runs its body, so a
query or script with one is reported when the body holds an `EXPLAIN` statement,
also in a string that it may execute. The body of a function only defines it and
is not read.

A batch query can have a known start even when the row count varies.
For example, a constant `WITH` clause that joins rows of numbered parameters
cannot introduce a second statement if the list has no other writers and
the fixed text has no semicolons. A row supplied by a caller could contain
another statement and leaves the query unproven.

## Valid example

The TypeScript examples use the configured executors from `@acme/db` and a
`beginTransaction` factory from `src/db.ts` with `rollbackOnDispose: true`.
They omit the database module implementations.

```sql
-- benchmarks/update.sql
BEGIN;
EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 42;
ROLLBACK;
```

```ts
// benchmarks/client.ts
import { getClient } from "@acme/db";

const client = await getClient();
await client.query("BEGIN");
try {
  await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = $1", [42]);
} finally {
  await client.query("ROLLBACK");
}
```

```ts
// benchmarks/factory.ts
import { beginTransaction } from "../src/db";

await using transaction = await beginTransaction();
await transaction("EXPLAIN ANALYZE DELETE FROM sample_jobs");
await transaction.rollback();
```

## Counterexample

```sql
-- benchmarks/update.sql
EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 42;
```

```ts
// benchmarks/probe.ts
import { write } from "@acme/db";

await write("EXPLAIN ANALYZE DELETE FROM sample_jobs");
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-explain-write-rollback.md).
