# `postgres-materialized-view-shape`

<!-- cspell:ignore dbmate -->

Migration replay skips rollback SQL until the next Up marker or the end of
the file. It recognizes Goose (`-- +goose Down`), dbmate (`-- migrate:down`),
sql-migrate (`-- +migrate Down`) and node-pg-migrate (`-- down migration`).
An index created only in Down no longer hides a missing index on a
materialized view deployed by Up.

## Setup

For overloaded functions with trailing defaults, qualify the call and give the
supplied arguments exact types. If two declarations share that prefix, supply
the remaining arguments to identify the intended overload.

When replay warns about declared columns and `GROUP BY`, qualify an input key
with its table alias. For an output alias, use the final name directly in the
projection and keep the grouping reference consistent with it.

Replay also warns when it cannot preserve a grouping expression while renaming
outputs. For `SELECT b.id + 1 FROM batches AS b GROUP BY b.id + 1`, `GROUP BY 1`
groups by the same expression because it is the first projected value. Use that
ordinal only when the key means exactly that value. For example, grouping by
`b.id` with the same projection refers to the input column. Keep that key
qualified. Check nested names in `ROLLUP`, `CUBE` and `GROUPING SETS` for alias
conflicts before renaming outputs.

Use `postgres-materialized-view-shape` to require refresh and read indexes and
bounded base-table reads. Adopt with application-level `severity: advisory`.
The default severity is `error`. [PostgreSQL source analysis](../postgres-source.md).

<!-- cspell:ignore uuidv localtimestamp nonpartial refreshable -->

A PostgreSQL schema rule for refreshable, indexed materialized views
whose definitions constrain growing base tables.

```yaml
rules:
  - rule: postgres-materialized-view-shape
    scope: repository
    severity: advisory
    options:
      sqlInclude: [migrations/*.sql]
      minAdditionalIndexes: 1
      windowFunctions: [fn_min_uuidv7]
```

## Why and when

Concurrent refresh needs a unique index. Ranking reads need their own access
path, and a materialized view over growing tables should not accumulate an
unbounded history. The rule replays SQL selected by `options.sqlInclude`, project PostgreSQL
`sqlInclude`, or `postgresCatalog.sqlInclude`. To supply observed index
state or fill gaps in replay, use `schemaCatalogPath` or
`--connection-env` (`connectionEnv` in the Node API). See the
[schema supplement guide](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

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

## Options and defaults

| Option                 | Default  | Meaning                                                                                                                                          |
| ---------------------- | -------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `sqlInclude` | Inherited | Globs selecting the ordered SQL migrations. |
| `schemaCatalogPath` | Optional | Saved PostgreSQL evidence. Inherited when a selected project declares it. |
| `minAdditionalIndexes` | `1`      | Nonnegative integer count beyond the refresh unique index.                                                                                       |
| `windowFunctions`      | `[]`     | PostgreSQL function names accepted in key predicates, including equality. Match schema qualification and quote mixed-case or dotted identifiers. |
| `allowBaseTables`      | `[]`     | `{table, reason}` entries for bounded-size base tables. Reasons must be nonempty.                                                                |
| `allow`                | `[]`     | Standard `{object, reason}` catalog finding exceptions.                                                                                          |

The rule uses the shared application `severity`: the default `error` fails
`check` when findings remain. The example above sets `severity: advisory` so
findings appear in `advisories` without failing the check. Remove that setting
or use `severity: error` to enforce the rule. With the rule absent or disabled
it performs no analysis. If the rule has multiple applications, the shared
[severity policy](../docs/configuration/rules.md#severity) applies: any error
application keeps the rule failing.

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

## Fix

Replay expands `SELECT *` and `SELECT source.*` through CTEs without recursion
when a single source has known, ordered, unambiguous columns. If a diagnostic
names a wildcard, list the columns explicitly or supply the source layout
through the selected migrations or a complete catalog.

If the finding also names an unbound routine in an ordinary view, include its
declaration in the selected migrations and use argument types that identify
its signature. Check calls inside aggregate filters as well.

Add a nonpartial, column-only unique index for concurrent refresh and the
configured number of additional read indexes. Add an indexed range predicate
or a configured key-window function to every growing base-table read. Use a
reasoned base-table allowance only for tables whose size is bounded by their
domain contract, then regenerate the catalog.

For an unsupported `FROM` function, expose its base-table reads in a bounded
CTE or derived `SELECT`, with the window at each actual read. Move a
set-returning call into the `SELECT` projection only when that rewrite
preserves the query's results, row multiplicity, and correlation. If no
supported equivalent preserves the semantics, allow the materialized view
under `options.allow` with a reason. A base-table allowance does not suppress
an unsupported `FROM` factor. For a named-table or CTE column-list alias,
move column renaming into the `SELECT` projection and use catalog column names
in predicates. Replace sampling or source extensions with an equivalent
supported query only when its semantics are preserved; otherwise record a
reasoned whole-view allowance.

## Analysis

### Effort

Runs at `max` only. A requested `low` effort falls back to `max` with the
standard warning. The rule reads only the selected schema catalog and does
not collect executor facts from TS/JS.

### Unanalyzable inputs

A materialized view without an `indexes` key has unknown index metadata,
as in older format-version-2 snapshots. The rule emits one catalog finding
asking you to regenerate with `no-mistakes postgres catalog --coverage complete`,
and skips index requirements for those views. It still checks their definitions.
An explicit `"indexes": {}` records that there are no indexes and produces the
usual unique-index and additional-index findings. Regeneration requires the
connection and output arguments documented by [`postgres catalog`](../docs/cli/postgres.md).

A missing, unreadable, or invalid catalog is a configuration error. An ordering-only catalog produces an incomplete-input error; regenerate it with `postgres catalog --coverage complete`. A definition
that the shared SQL parser cannot analyze, an unsupported `TABLE` set-operation
arm, a parenthesized join, or an unsupported `FROM` factor is reported for
review; it does not establish that its base tables are bounded. The rule does not infer application
growth rates or inspect refresh scheduling.

## Suppression

Prefer an explicit catalog exception with a reason:

```yaml
rules:
  - rule: postgres-materialized-view-shape
    scope: repository
    severity: advisory
    options:
      sqlInclude: [migrations/*.sql]
      allow:
        - object: materialized-view:legacy_totals
          reason: Refresh and access-path redesign tracked separately
```

The standard `no-mistakes-disable-file postgres-materialized-view-shape`
directive is also supported on the catalog file. Catalog findings have no
SQL source line, so line and next-line directives cannot target a definition
embedded in a JSON string. Suppression caveat: allowances document an
exception; they do not prove that the view is bounded or refreshable.

## Node API

Async `check()` and `analyzeProject()` check reports run the same configured
rule and honor the same application `severity`. The package exports
`PostgresMaterializedViewShapeOptions`,
`PostgresMaterializedViewBaseTableAllowance`, and
`PostgresMaterializedViewShapeAllowEntry`.

## Related rules

- [`postgres-required-predicates`](postgres-required-predicates.md) checks query predicates.
- [`postgres-bounded-statements`](postgres-bounded-statements.md) checks statement cardinality.
- [`postgres-required-comments`](postgres-required-comments.md) checks catalog object documentation.

## Stale exceptions

An `allowBaseTables` entry is used when it suppresses an unbounded-table
finding. A predicate that already bounds the table leaves the entry unused. The
rule also checks `allow` entries for materialized-view findings. With complete
catalog evidence, stale entries are reported as `unused-allow-entry`. Set
`reportUnusedAllowEntries: report` to fail the check on stale entries.

For a view that scans a small reference table without a bound, add the table
and its reason under the application’s options.

```yaml
# Partial: under the rule's `options`
allowBaseTables:
  - { table: countries, reason: Size capped by the country-code catalog }
```
