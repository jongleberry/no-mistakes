# `postgres-redundant-index`

## Why and when

Use this rule during schema review to remove duplicate write and maintenance
cost from indexes that add no lookup power.

The default SQL scan checks declarations in files. A rule-local catalog path
requires catalog mode so a successful SQL scan cannot be mistaken for a check
of the supplied snapshot.

## What it catches/requires

A live btree index is redundant when its keys are a strict prefix of another
btree index on the same table with the same predicate and compatible includes.
Unique shorter indexes remain meaningful and are not flagged. The implicit
index behind a `UNIQUE` or `PRIMARY KEY` constraint counts at the position of
its own statement, so a `DROP TABLE` written before that statement does not
remove it, while one written after does.

In SQL-file and catalog mode, the rule also compares equal btree keys on the
same table. For non-unique indexes with matching operator classes, ordering,
NULL placement, predicate and included columns, keep an index attached to a
partitioned parent if present. Otherwise keep the first index by name. The
finding names the covering index so a group of duplicates keeps one copy.

When SQL replay cannot establish that both indexes survive on the same
table, the finding stays on the index declaration. Its message names the
first blocking statement by file and line. For example, a call that could
drop several indexes gives each affected pair the same location.

A unique index or primary key also covers a plain index with matching keys
and predicate if it provides all the included columns. For a single key,
a backward scan can reverse the direction and NULL placement together.
Two unique indexes are both retained because either may enforce a constraint
or support a foreign key.

Expression indexes can serve different searches even when the expressions
look identical. For example, `LOWER(username) text_pattern_ops` supports
prefix searches that the default operator class may miss. The rule leaves
that pair alone. In both SQL and catalog mode, it checks the operator class,
sort direction and NULL placement of every key, including any plain columns
beside an expression. Two otherwise matching indexes on `LOWER(username)`
still require review because the function bindings may differ.

Table, schema, column and index names compare the way PostgreSQL reads them: a
quoted name as written, an unquoted name in lower case. `ON "Kept"` and
`ON Kept` are different tables; `ON Folded` and `ON folded` are one. The same
reading decides whether a `DROP TABLE` or `DROP INDEX` removes an index.

<!-- cspell:ignore dbmate -->

Migration replay skips rollback SQL until the next Up marker or the end of
the file. It recognizes Goose (`-- +goose Down`), dbmate (`-- migrate:down`),
sql-migrate (`-- +migrate Down`) and node-pg-migrate (`-- down migration`).
A `SET search_path` in Down no longer hides repeated index or function
definitions in Up. SQL statement policies still check the rollback setting.

## Valid example

```sql
CREATE INDEX events_topic_created_idx ON events (topic_id, created_at);
```

## Counterexample

```sql
CREATE INDEX events_topic_idx ON events (topic_id);
CREATE INDEX events_topic_created_idx ON events (topic_id, created_at);
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-redundant-index.md).
