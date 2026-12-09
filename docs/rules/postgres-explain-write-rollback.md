# `postgres-explain-write-rollback`

## Why and when

`EXPLAIN ANALYZE` executes the statement it measures. A script run with
autocommit can persist a write, as can a script that explicitly commits its
transaction. Use this opt-in rule for standalone PostgreSQL scripts where the
transaction boundaries are visible in one file.

## What it catches/requires

The rule reports an executing `EXPLAIN ANALYZE` or `EXPLAIN (ANALYZE TRUE)`
of a direct or CTE `INSERT`, `UPDATE`, `DELETE`, or `MERGE` when it runs under
autocommit or its transaction ends in `COMMIT`. The finding points to the
outer `EXPLAIN` keyword. Plan-only EXPLAIN and read-only SELECT plans pass.

## Valid example

```sql
-- benchmarks/update.sql
BEGIN;
EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 42;
ROLLBACK;
```

## Counterexample

```sql
-- benchmarks/update.sql
EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 42;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-explain-write-rollback.md).
