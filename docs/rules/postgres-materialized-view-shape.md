# `postgres-materialized-view-shape`

<!-- cspell:ignore dbmate -->

Migration replay skips rollback SQL until the next Up marker or the end of
the file. It recognizes Goose (`-- +goose Down`), dbmate (`-- migrate:down`),
sql-migrate (`-- +migrate Down`) and node-pg-migrate (`-- down migration`).
An index created only in Down no longer hides a missing index on a
materialized view deployed by Up.

<!-- cspell:ignore uuidv localtimestamp nonpartial refreshable -->

## Why and when

Concurrent refresh needs a unique index. Ranking reads need their own access
path, and a materialized view over growing tables should not accumulate an
unbounded history. The rule replays SQL selected by `options.sqlInclude`, project PostgreSQL
`sqlInclude`, or `postgresCatalog.sqlInclude`. To supply observed index
state or fill gaps in replay, use `schemaCatalogPath` or
`--connection-env` (`connectionEnv` in the Node API). See the
[schema supplement guide](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

A cascading function drop can remove a partial index through an operator
in its predicate. If replay cannot prove which indexes remain, the rule
warns that it cannot verify the refresh and read indexes. With
`unanalyzable: report` it also emits a finding. Both `advise` and `ignore`
retain the warning and omit that finding. Known missing indexes still
produce findings. Supply a complete catalog or a live connection to verify
the surviving indexes.

A declared column list can rename a grouped result without hiding its base-table
reads. For example, `SELECT b.id FROM batches AS b GROUP BY b.id` keeps the same
grouping key when the view names the result `key_id`. Ordinals and bare names
that retain the same output matches also keep their binding. If the list renames
`id AS label` to `key_id` in a query grouped by `label`, replay warns that the
grouping may change. PostgreSQL gives input columns precedence over output
aliases in `GROUP BY`, so substituting an output position could change the result.

The same check applies when `ALTER VIEW` or `ALTER MATERIALIZED VIEW` renames a
column. In `SELECT id, count(*) AS total FROM samples GROUP BY id`, renaming
`total` preserves the definition. Renaming `id` leaves the definition unproven
because the bare key loses its matching output name.

Refresh scheduling and per-view EXPLAIN checks are outside its scope.

## What it catches/requires

Each materialized view needs
a unique index suitable for concurrent refresh and at least
`minAdditionalIndexes` other indexes. A partial or expression unique index
does not establish the concurrent-refresh requirement. The refresh index must be immediate. When observed index state is available, it must also be valid, ready, and live.

Every base table is presumed growing unless `allowBaseTables` names it with
a reason. The defining query must constrain each read through either a range
on an indexed column (including a range with a configured `windowFunctions`
call on any usable nonpartial B-tree index, or on a partial B-tree index whose
predicate terms are all explicitly present as unconditional conjuncts) or an
equality comparison on the leading column of a primary or unique key using a
configured `windowFunctions` function. A predicate
on a bounded driver also bounds a lookup joined through its full primary key
or a nonpartial unique key, including correlated `EXISTS`, `NOT EXISTS`, and
scalar subqueries, positive `IN (SELECT pk FROM t)` semi-joins that appear as
top-level `AND` conjuncts of `WHERE` or an inner join's `ON` over a bounded
outer expression (not inside `OR`, `NOT`, or the `SELECT` list), and
plain-`SELECT` ordinary views whose pushed equality columns cover a complete
primary or nonpartial unique key of a non-nullable base table (refusing views
whose `SELECT` list contains a window, set-returning, or volatile/unproven
function). Each view reference is judged at its own position, so a pushed key
on one reference (including through a reused CTE) never exempts another
reference. Using the key proof shared with
`postgres-bounded-statements`: a join on `lower(n.name)` counts too when
`CHECK (name = lower(name))` keeps the unique column in lower case. Every column of a composite lookup key must be
equated to bounded inputs or scalar constants in every predicate alternative,
with at least one key column supplied by a bounded driver. Constants can
complete a composite lookup key; they do not establish a window alone.
A bounded CTE (including a CTE with non-empty `GROUP BY` over bounded `FROM`
items) or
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
A qualified call such as `public.is_active(1)` can identify an integer overload
even when a text overload also accepts one argument through trailing defaults.
If two declarations have the same supplied integer prefix and both can omit
their remaining arguments, replay keeps the definition unproven.

Migration replay preserves `COUNT(*) FILTER (WHERE ...)` when the aggregate
can be bound to `pg_catalog.count`. The `FILTER` applies to the aggregate's
input rows and does not by itself bound the underlying table scan.
Bare `COUNT()` lacks the wildcard required for this proof. Replay expands
`SELECT *` and `SELECT source.*` through CTEs without recursion when a single
source has known, ordered, unambiguous columns. For example,
`WITH batch AS (SELECT * FROM parcels) SELECT count(*) FILTER (WHERE ready) FROM batch`
still reads all parcels. If replay cannot expand a wildcard, the warning names
it.
When refresh analysis reaches an ordinary view with an unresolved routine,
the finding names both the view and the call, even when a wildcard also
prevents replay from proving the definition.

Range proofs require the leading column of a valid, ready, live B-tree index
(primary and unique constraints also establish their backing index). A partial
index counts only when every term of its predicate is also an unconditional
conjunct of the query. The bound belongs in the SELECT that reads the base
table; predicates on an outer CTE are not pushed into its definition. For a
referenced view, only equality on a complete primary or nonpartial unique key
of a plain-`SELECT` view is pushed in. Flatten
parenthesized joins into explicit joins with base-table WHERE bounds when a
definition needs review.

A qualified column of a constant `VALUES` CTE (single-row or multi-row,
including `SELECT ... FROM (VALUES ...)`) or a constant `SELECT` CTE
without recursion can supply the same window as its inline scalar expression.
CTE column names
and aliases are respected, including `column1` for unnamed `VALUES` outputs.
Non-scalar `VALUES` rows, relation-reading CTEs, subquery-valued bounds, and
arbitrary functions do not establish constant window values.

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
has no `via view` suffix. The suggested bound belongs inside the
named definition, in the SELECT that reads the table. An outer filter can
leave that inner scan unbounded. Separate direct and referenced reads remain separate
findings, even when they read the same table. Findings use the view definition's
migration file and line where available, so SQL suppression comments apply.
If migration replay loses track of the view's indexes, the message also
identifies the statement that made the index inventory uncertain when its
location is known.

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

The indexed order-number range bounds the base-table read. The materialized
view has a unique index for concurrent refresh and an additional ranking index.

```sql
-- migrations/01_schema.sql
CREATE TABLE orders (id uuid PRIMARY KEY, score integer, order_number bigint);
CREATE INDEX orders_order_number ON orders (order_number);

CREATE MATERIALIZED VIEW recent_orders AS
SELECT id, score FROM orders WHERE order_number >= 1000;
CREATE UNIQUE INDEX recent_orders_id ON recent_orders (id);
CREATE INDEX recent_orders_score ON recent_orders (score);
```

## Counterexample

```sql
-- migrations/01_schema.sql
CREATE TABLE orders (id uuid PRIMARY KEY, score integer, order_number bigint);
CREATE MATERIALIZED VIEW all_orders AS SELECT id, score FROM orders;
```

This has no refresh index, no ranking index, and no bound on `orders`.
Whole-table aggregates such as `SELECT count(*) FROM orders` still read
unbounded input. For a primary key `(tenant_id, id)`, a window on `id` alone
also remains unbounded because it does not lead that key's index. Joining a
lookup on only `id` does not complete the composite key either.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-materialized-view-shape.md).

## Stale exceptions

An `allowBaseTables` entry is used when it suppresses an unbounded-table
finding. A predicate that already bounds the table leaves the entry unused. The
rule also checks `allow` entries for materialized-view findings. With complete
catalog evidence, stale entries are reported as `unused-allow-entry`.
