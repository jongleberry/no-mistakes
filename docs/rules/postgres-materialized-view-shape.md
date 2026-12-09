# `postgres-materialized-view-shape`

<!-- cspell:ignore uuidv localtimestamp nonpartial refreshable -->

## Why and when

Concurrent refresh needs a unique index. Ranking reads need their own access
path, and a materialized view over growing tables should not accumulate an
unbounded history. Enable this rule when reviewing schema catalog changes. It
needs complete catalog facts, including index state. Supply a saved
`schemaCatalogPath` or a live database through `check --connection-env <NAME>`
(or the Node API's `connectionEnv`); with a migration scope
(`postgresCatalog.sqlInclude` or project PostgreSQL `sqlInclude`) and no catalog,
the rule skips with a warning because migration SQL alone cannot establish
every input; with neither a catalog nor a migration scope, omitting
`schemaCatalogPath` is a configuration error (exit 2). See the
[schema supplement guide](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for input selection and skip behavior.
Refresh scheduling and per-view EXPLAIN checks are outside its scope.

## What it catches/requires

Only catalog `views` entries with `materialized: true` are checked. Each needs
a unique index suitable for concurrent refresh and at least
`minAdditionalIndexes` other indexes. A partial or expression unique index
does not establish the concurrent-refresh requirement. The refresh index must also be valid, ready, live, and immediate.

Every base table is presumed growing unless `allowBaseTables` names it with
a reason. The defining query must constrain each read through either a range
on an indexed column or a comparison on the leading column of a primary or unique key
using a configured `windowFunctions` function (including equality). A predicate
on a bounded driver also bounds a lookup joined through its full primary key
or a nonpartial unique key, using the key proof shared with
`postgres-bounded-statements`. Every column of a composite lookup key must be
equated to bounded inputs or scalar constants in every predicate alternative,
with at least one key column supplied by a bounded driver. Constants can
complete a composite lookup key; they do not establish a window alone.
A bounded CTE or
derived SELECT can also drive these lookups; aggregate and LIMIT output caps
do not establish bounded base-table reads. An incomplete key,
a join without a unique key, or an unbounded driver still leaves the lookup
unbounded. Ordinary table inheritance parents (`INHERITS`) do not enforce their
primary or unique keys across child tables, so a parent's key does not establish
a `windowFunctions` key predicate or key-lookup join bound on non-`ONLY` view
scans; declaratively partitioned parents (`PARTITION BY`), leaf child tables,
and ordinary tables without descendants keep their key proofs. An ordinary equality, a limit, or
an arbitrary function name does not establish a window. Plain time ranges may
use `now`, `current_timestamp`, `current_date`, or `localtimestamp`. Definitions use the existing SQL view parser and
required-predicate analysis; the request catalog shares parsed definitions with other view checks. Unsupported definitions are reported for review.

Range proofs require the leading column of a valid, ready, live, nonpartial
B-tree index (primary and unique constraints also establish their backing
index). The bound belongs in the SELECT that reads the base table; predicates
on an outer CTE or referenced view are not pushed into its definition. Flatten
parenthesized joins into explicit joins with base-table WHERE bounds when a
definition needs review.

A qualified column of a single-row `VALUES` CTE or a constant `SELECT` CTE
without recursion can supply the same window as its inline scalar expression.
CTE column names
and aliases are respected, including `column1` for unnamed `VALUES` outputs.
Multiple-row CTEs, relation-reading CTEs, subquery-valued bounds, and arbitrary
functions do not establish constant window values.

Supported `FROM` sources are plain tables, catalog views, CTE references,
and derived `SELECT` subqueries, with ordinary alias names and explicit joins.
Sampling, version clauses, hints, and other source extensions require review.
Column-list aliases on named tables, catalog views, or CTE references also
require review because they can change which catalog column a predicate names.
Derived `SELECT` column-list aliases remain supported: they do not change the
inner base-table proof. Function calls in `FROM`, `UNNEST`, and other unsupported
`FROM` factors produce a definition-review finding, even when their arguments
are constants.
Subqueries inside function arguments may read growing tables that the source
collector cannot establish as bounded. `windowFunctions` configures predicate
functions; it does not exempt a function used as a `FROM` source.

Every nested query must be visited by the shared source collector. A subquery
hidden in a location such as `DISTINCT ON` or a named `WINDOW` clause requires
review; ordinary expressions in those clauses remain supported. Move such a
subquery into an explicit CTE or derived `SELECT`, with bounds at its base-table
reads, when that rewrite preserves the query's semantics.

Findings identify the materialized view and the missing index or unbounded
base table. A read inside a referenced view includes its path, for example
`unbounded base table records via view some_view`. A direct unbounded read
has no `via view` suffix. Separate direct and referenced reads remain separate
findings, even when they read the same table. Catalog scope filters apply to
`schemaCatalogPath`.

## SQL examples

A compliant migration creates the bounded view and both access paths:

```sql
CREATE MATERIALIZED VIEW recent_orders AS
SELECT id, score FROM orders
WHERE id >= fn_min_uuidv7(now() - interval '7 days');
CREATE UNIQUE INDEX recent_orders_id ON recent_orders (id);
CREATE INDEX recent_orders_score ON recent_orders (score DESC);
```

A bounded driver may read lookup rows by their complete keys, with a window
supplied by a one-row CTE. `posts.id` must lead a primary key, unique
constraint, or eligible btree, because the inlined `fn_min_uuidv7` range is a
key predicate on `posts`. `users.id` must be its primary or unique key so
`u.id = p.author_id` is a complete-key lookup:

```sql
CREATE MATERIALIZED VIEW recent_authors AS
WITH w AS (VALUES (fn_min_uuidv7(now() - '7 days'::interval)))
SELECT p.id, u.name FROM posts p
JOIN w ON p.id >= w.column1
JOIN users u ON u.id = p.author_id;
CREATE UNIQUE INDEX recent_authors_id ON recent_authors (id);
CREATE INDEX recent_authors_name ON recent_authors (name);
```

A timestamp range may also use `WITH w(days) AS (VALUES (7))` and
`published_at > CURRENT_TIMESTAMP - w.days * INTERVAL '1 day'`, provided
`published_at` leads an eligible index.

The counterexample migration has no indexes or base-table window:

```sql
CREATE MATERIALIZED VIEW all_orders AS SELECT id, score FROM orders;
```

## Valid example

Compliant example: the generated catalog records the window and both indexes.
Configure `windowFunctions: [fn_min_uuidv7]` and retain `orders.id` as a
primary or unique key. A plain range on an indexed timestamp column is another
supported window.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": { "id": { "dataType": "uuid" }, "score": { "dataType": "integer" } },
      "primaryKey": { "columns": ["id"] }
    }
  },
  "views": {
    "recent_orders": {
      "materialized": true,
      "definition": "SELECT id, score FROM orders WHERE id >= fn_min_uuidv7(now() - interval '7 days')",
      "indexes": {
        "recent_orders_id": {
          "unique": true,
          "valid": true,
          "ready": true,
          "live": true,
          "accessMethod": "btree",
          "keys": [{ "column": "id", "expression": "id" }]
        },
        "recent_orders_score": {
          "valid": true,
          "ready": true,
          "live": true,
          "accessMethod": "btree",
          "keys": [{ "column": "score", "expression": "score" }]
        }
      }
    }
  }
}
```

## Counterexample

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": { "id": { "dataType": "uuid" }, "score": { "dataType": "integer" } },
      "primaryKey": { "columns": ["id"] }
    }
  },
  "views": {
    "all_orders": {
      "materialized": true,
      "definition": "SELECT id, score FROM orders",
      "indexes": {}
    }
  }
}
```

This has no refresh index, no ranking index, and no bound on `orders`.
Whole-table aggregates such as `SELECT count(*) FROM orders` still read
unbounded input. For a primary key `(tenant_id, id)`, a window on `id` alone
also remains unbounded because it does not lead that key's index. Joining a
lookup on only `id` does not complete the composite key either.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-materialized-view-shape.md).
