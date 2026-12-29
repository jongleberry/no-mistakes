# `postgres-indexed-predicates`

## Why and when

A lookup can keep returning the right rows after a migration drops its index.
On a large table, each call can then read the whole table. This opt-in check
looks for a usable leading key on the tables the project names.

## What it catches

A SELECT, UPDATE or DELETE needs just one mandatory filter with a usable
leading key. Equality, IN, bound `= ANY`, ranges, null tests and boolean
columns can qualify. A partial index needs every part of its AND predicate
in the query. An expression index needs the matching expression.

PostgreSQL can apply a grouping-key filter before it forms groups. For
example, `GROUP BY shade HAVING shade = 8 AND count(*) > 1` can use an
index on `shade`. The count condition alone needs no lookup index. A key
omitted by a grouping set and a comparison to `random()` stay above the scan.

A saved catalog can spell a string predicate with casts or turn an IN
list into an array comparison. Matching uses the parsed expressions and
column types, so these changes in spelling preserve coverage. A range
such as `expires_at < now() - interval '1 day'` has a stable bound.
A volatile clock leaves the lookup uncertain.

A B-tree can support `deleted_at IS NULL` even if another column in the
filter lacks an index. Equality on a B-tree or hash index needs a compatible
collation. Ranges need ordinary ordering. Primary and unique keys count
when their backing indexes are usable. An observed index must be valid,
ready and live.

The check recognizes common BRIN ranges, GIN array and JSONB operations
and GiST network lookups. A matching key with unknown operator support
or collation makes the result unanalyzable unless another probe covers
the lookup. A comparison wrapped in a boolean test, a dynamic filter or
a disjunction can also leave coverage uncertain.

An outer filter or join preserves a covered lookup inside a derived table,
CTE or UNION ALL arm, including sources of UPDATE FROM and DELETE USING.
Without local proof, the check reports that uncertainty. This includes
outer filters over TABLE arms. PostgreSQL may still choose a scan.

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
