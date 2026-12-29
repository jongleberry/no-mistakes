# `postgres-indexed-predicates`

## Why and when

A lookup can keep returning the right rows after a migration drops its index.
On a large table, each call can then read the whole table. This opt-in check
looks for a usable leading key on the tables the project names.

## What it catches

The check considers mandatory equality, IN, bound `= ANY` and range filters
in SELECT, UPDATE and DELETE. A usable leading key covers the lookup even
when other AND conditions are complex. A partial index needs every part of
its AND predicate in the query. An expression index needs the matching
expression. Range filters need ordinary ordering. PostgreSQL may still
choose a scan.

Primary and unique keys count when their backing indexes are usable.
An observed index must be valid, ready and live. Unknown ordering, dynamic
filters, joins and filters through a derived table or CTE can leave the
lookup unanalyzable.

## Valid example

Only one required filter needs an index. Here the primary key covers the lookup.

```sql
CREATE TABLE uploads (id bigint PRIMARY KEY, batch_id bigint NOT NULL, body text);
SELECT id FROM uploads WHERE id = $1 AND batch_id = $2;
```

## Counterexample

The primary key orders the result but does not support the filter. Adding
`CREATE INDEX ON uploads (batch_id)` covers this query. Dropping that
index brings the finding back.

```sql
SELECT id FROM uploads WHERE batch_id = $1 ORDER BY id;
```
