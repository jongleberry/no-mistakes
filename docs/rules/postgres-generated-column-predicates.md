# `postgres-generated-column-predicates`

## Why and when

A static `ALTER TABLE ... SET SCHEMA` moves the table with its generated
columns intact. After the move, an unqualified reference can reach a different
table with the same name earlier in the search path. Moving a table to its
current schema leaves it unchanged. If replay cannot resolve the source or
a different table occupies the destination, the statement remains subject to
the configured unanalyzable SQL policy.

A virtual generated timestamp has no btree of its own, and a stored copy needs
a second index. Filtering or sorting on `created_at` when it is
`uuid_extract_timestamp(id)` cannot use the primary-key index. Comparing or
ordering `id` against a UUIDv7 bound returns the same rows. Enable this on
application queries that read those generated columns.

## What it catches/requires

The rule reads bare column uses from statement facts and generated columns from
migration schema facts. It tracks a generated column when the expression is a
call to one of `functions`, that call has one bare column argument, and, by
default, that argument is the table's only primary-key column.
`extraGeneratedColumns` adds columns whose tables are created outside the
scanned SQL.

It reports a tracked column used in a comparison in `WHERE` or `JOIN ON`, or
used in `ORDER BY`, when that clause is enabled. It does not report a
SELECT-list use, `IS NULL` / `IS NOT NULL`, a column wrapped in a function, or
`GROUP BY`. An unqualified name that matches more than one joined relation is
not reported.

For native SQL, a statically known `search_path` selects the relation at
the predicate's source position. A qualified reference uses its named schema.

A standalone `TABLE orders ORDER BY created_at` is a query over `orders`, so
its ordering of a generated column is checked like a SELECT query.

With no options, the rule still tracks `uuid_extract_timestamp` of a
single-column primary key and checks `where`, `join`, and `order-by`. It
reports nothing until schema SQL defines such a column and a query uses it.

Every complete [SQL alternative](../postgres-facts.md#finite-sql-alternatives)
of a branching executor call is checked, up to 16 versions. If only one path
filters or orders on a tracked generated column, that path is still reported;
all paths using the source key pass without an unanalyzable finding. Findings
keep branch-fragment source locations for suppressions. Opaque or over-cap
calls retain `unanalyzableSql` behavior.

## Valid example

The schema definitions make `orders.created_at` generated and
`invoices.created_at` ordinary. Both are selected by `sqlInclude`.

```sql
CREATE TABLE orders (
  id uuid PRIMARY KEY,
  created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED
);
CREATE TABLE invoices (id uuid PRIMARY KEY, created_at timestamptz);

SELECT id, created_at FROM orders ORDER BY id DESC LIMIT 20;
SELECT id FROM orders WHERE id > $1;
SELECT id FROM orders WHERE created_at IS NULL;
SELECT min(created_at) FROM orders;
SELECT id FROM invoices ORDER BY created_at;
```

`invoices.created_at` is a plain column, so ordering by it is allowed.

## Counterexample

```sql
CREATE TABLE orders (
  id uuid PRIMARY KEY,
  created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED
);

SELECT id FROM orders WHERE created_at > $1;
```

```sql
CREATE TABLE orders (
  id uuid PRIMARY KEY,
  created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED
);

SELECT id FROM orders ORDER BY created_at DESC LIMIT 20;
```

```sql
CREATE TABLE orders (
  id uuid PRIMARY KEY,
  created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED
);

SELECT o.id FROM orders o WHERE o.created_at BETWEEN $1 AND $2;
```

`orders.created_at` is `uuid_extract_timestamp(id)` and `id` is the primary key.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-generated-column-predicates.md).
