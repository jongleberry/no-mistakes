# `postgres-required-predicates`

For Rust SQLx, see [executor configuration](../docs/configuration/rules.md#rust-sqlx-executors).

`executorNames` replaces the default `[query, read, write]` list; it does not
extend it. Use `extraExecutorNames: [readPool, writePool]` to keep the defaults
and add names. Setting both options is a configuration error. When a replacement
omits a default name imported from `importSpecifier` and called in scoped files,
`check` emits a configuration warning naming the rule or project, the omitted
name, an example call site, and the fix. See
[executor selection](../docs/configuration/rules.md#postgresql-executor-selection).
`excludeExecutorNames: [query]` removes names after replacement or default-plus-extra
selection and acknowledges intentional omitted defaults. `check` warns about
exclusions that are not default names or are never imported from the selected
module and called in scoped files. `executorOptionProperties` is invalid for
this rule: it carries transaction routing metadata, which predicate analysis
does not use.

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Require configured predicates whenever a query reads a named PostgreSQL
relation. A relation may require textual predicate fragments, named columns,
or — when `partitionKeys` is `require` — every column of its catalog partition
key. Table names come from configuration and the schema catalog, not from
hardcoded conventions. With `requireMatches` omitted, `relations` empty and `partitionKeys` left at
`off`, the rule reports nothing.

The rule reads prepared statement facts (`CheckFactPlan.postgres_dml`):
matching `.sql` files plus statically recoverable embedded executor SQL. It
does not re-parse SQL. Embedded calls with
complete SQL alternatives
are checked version by version, up to 16 versions per call. A predicate present
only on one branch cannot satisfy another branch: choosing a tenant-filtered
query or an unfiltered query reports the unfiltered path. Findings retain the
physical branch-fragment lines for suppressions. Versions sharing a physical
SQL token and finding target merge into one diagnostic. Its message preserves
every distinct missing requirement, including requirements missing on
different versions. Opaque, over-cap, or unparseable SQL fails closed unless
`unanalyzableSql` is `ignore` or `advise`.

```yaml
rules:
  - rule: postgres-required-predicates
    scope: repository
    options:
      executorNames: []
      sqlInclude: ["**/*.sql"]
      schemaCatalogPath: db/schema.json
      partitionKeys: require
      relations:
        - table: topics
          require:
            - parent_id IS NOT NULL
        - table: orders
          requireColumns: [account_id]
      unanalyzableSql: fail
```

## Require a key match for each read

```yaml
rules:
  - rule: postgres-required-predicates
    scope: repository
    options:
      sqlInclude: ["**/*.sql"]
      importSpecifier: "@example/db"
      executorNames: [query]
      requireMatches:
        - sourceTable: records
          sourceColumn: id
          table: visibility
          column: record_id
```

Each entry requires a separate instance of `table` for every read of
`sourceTable`. Use PostgreSQL identifiers for both relations and single
identifiers for the columns. A bare name on either side matches by table name.
When both names include a schema, the schemas must agree. Omit `requireMatches` to disable it. An empty list is invalid.
The option works alone or alongside `relations` and `partitionKeys`.

Fix an unmatched alias with a mandatory inner join such as
`JOIN visibility v ON v.record_id = r.id`, a mandatory WHERE equality, or
`WHERE EXISTS (SELECT 1 FROM visibility v WHERE v.record_id = r.id)`.
Reversing the operands works. Check every alias and UNION branch separately.
A shadowing CTE or inner alias cannot prove the outer match. Unused SELECT
CTEs are skipped. Modifying CTEs run even without a reference, so check their
FROM, USING and INSERT inputs. Reads inside `CREATE TABLE AS`, ordinary and
materialized view definitions, `COPY (query) TO`, and cursor declarations are
checked too; a contained query the rule cannot project follows
`unanalyzableSql`. Pure write targets are excluded.

Use a simple projection such as `SELECT 1` in EXISTS. An ungrouped aggregate,
HAVING or an empty grouping set can produce a row without a matching input.
These uncertain proofs, incomplete queries (even without a visible source)
and uncertain key ownership follow `unanalyzableSql`.
Qualify both columns to resolve ambiguous ownership. Use the same suppression
directives as for other predicate findings at the reported read.

## Filtering the winning row

A required `retired_at IS NULL` can apply **after** `LIMIT 1`. This query keeps
a player only when the highest scoring badge is live.

```sql
SELECT p.id FROM players p
WHERE (SELECT b.retired_at IS NULL FROM badges b
       WHERE b.player = p.id ORDER BY b.points DESC LIMIT 1);
```

Moving the test into the inner WHERE can let a lower scoring live badge
replace a retired winner. Keep the test on the chosen row. A scalar result
must be a required filter. A LATERAL query can expose the boolean as
`live` for `WHERE best.live`, or expose the column for
`WHERE best.retired_at IS NULL` on an inner or cross join. Selecting the
value, testing it under OR or NOT, or checking EXISTS does not prove the
predicate. A LEFT JOIN's ON clause alone cannot reject the player.

For an intentional exception, put
`-- no-mistakes-disable-next-line postgres-required-predicates: reason`
above the JOIN naming the table. Existing directives on the first FROM
relation still cover the same SELECT. Remove stale directives when a
ranked filter now satisfies the rule.

## A guarded LEFT JOIN

A loan can return a book only if that book passes the withdrawal test.
Here `books.id` is a primary key, `loans.kind` is an enum, and a validated
`CHECK (kind = 'print' OR book IS NULL)` rules out a book on the map arm.

```sql
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x
              WHERE x.id = l.book AND x.withdrawn IS NULL)
   OR l.kind = 'map';
```

Without the CHECK, a map could return a withdrawn book. A CHECK marked
`NOT VALID` leaves old rows unchecked. Matching a different key, or making
the null test optional inside the EXISTS, also leaves the read unguarded.

Use explicit aliases and a direct equality on the same single-column
integer or UUID primary key. Combine positive `EXISTS` clauses with `AND`
in `WHERE` or the left join's `ON`. Each lookup can match the joined key
(`x.id = b.id`) or its source (`x.id = l.book`). Keep each inner null test
mandatory. A direct test such as `b.replaced_by IS NULL` also counts.
When `ON` has extra filters, correlate a `WHERE` lookup on `b.id` to share
the join's tests. A lookup on `l.book` can still read a row the join rejected.
`NOT EXISTS` cannot supply a missing test. For other arms use literal enum equality or
`IN` on the source alias. The catalog must prove uniqueness and exclude
a non-NULL join key for every alternative. Audit suppressions with
`reportUnusedDisableDirectives: report` after upgrading.

If the rule has no catalog, it cannot verify the key and CHECK. It reports
the read as unproven when one arm checks the joined row and the other arms
use distinct values of the same discriminator and look up other tables
through different keys. An unguarded alternative still produces a finding.

## Correlated subqueries on physical tables

The rule can now report an unproven predicate on a physical table as well as
a declared runtime table. Suppose `events(id, tenant_id)` requires a constraint
on `tenant_id` and `accounts` has only `account_id`.

```sql
SELECT e.id FROM events AS e(id, owner)
WHERE e.owner IN (SELECT owner FROM accounts);
```

The alias list renames `tenant_id` to `owner`. Since `accounts` has no `owner`,
PostgreSQL resolves the inner `owner` to the outer `e.owner`. If `accounts`
has any rows, every non-null tenant matches. The subquery supplies no
independent constraint.

Qualify a column that belongs to the inner table to make the constraint explicit.

```sql
SELECT e.id FROM events AS e(id, owner)
WHERE e.owner IN (SELECT a.account_id FROM accounts AS a);
```

## Why and when

Use this rule when some relations are unsafe to scan unbound (deleted rows,
unpublished rows, a required tenant column, or a partition key the planner
must see) and every SELECT, UPDATE, DELETE, and INSERT…SELECT must constrain
those columns.

## Bounded index probes

A single-table SELECT with a constant or parameter `LIMIT` may omit required
predicates when `schemaCatalogPath` proves an index whose first key is a plain
column constrained by equality to a literal or parameter. This also applies to
partition-key requirements. The index must be valid, ready, live, and non-partial; an expression key or
a later index column does not establish this exemption. Each nested SELECT must
qualify independently. The rule uses the same prepared SQL facts for standalone
SQL and configured embedded executor calls.

With an index on `(topic_id, id)`, this bounded probe passes:

```sql
SELECT * FROM topic_posts WHERE topic_id = $1 ORDER BY id LIMIT $2;
```

These still report a missing required predicate:

```sql
SELECT * FROM topic_posts WHERE topic_id = $1;          -- no LIMIT
SELECT * FROM topic_posts WHERE id = $1 LIMIT 10;       -- not the leading key
SELECT * FROM topic_posts WHERE topic_id > $1 LIMIT 10; -- range, not equality
```

The bounded example reports without catalog index facts. To fix a finding,
include the required predicate, or make the query a bounded equality probe on a
catalog-known leading index column and configure `schemaCatalogPath`. A LIMIT
on an outer query does not exempt an unbounded inner read.

## What it catches/requires

A standalone `TABLE topics` reads `topics` without a predicate and is checked
like `SELECT * FROM topics`. Each statement reports its own source line.

Existing configurations can report additional missing filters. For example,
`WHERE NOT (deleted_at IS NULL)` selects rows with a deletion timestamp, and
`WHERE note = 'deleted_at IS NULL'` compares text. Neither guarantees that
`deleted_at` is null. A filter on `archive.items.deleted_at` can satisfy a
requirement on bare `items` only when the catalog resolves both names to the
same table through an exact qualified key or a matching declared schema.

For a simple unqualified `column IS NULL` requirement, each occurrence of
the configured table must have that filter. In a join, qualify the column
with its table alias so ownership is clear. For example, `r.deleted_at IS NULL`
cannot satisfy a requirement on `items i`. Likewise, `i.deleted_at IS NULL OR
$1` allows deleted rows through. A filter such as `i.deleted_at IS NULL AND
(i.active OR $1)` guarantees the predicate.

Other `relations[].require` entries match WHERE/JOIN SQL as case-insensitive,
whitespace-normalized substrings.

`require` applies to SELECT, UPDATE and DELETE. Table names match as they do
for `requireColumns`: `table: posts` also matches `public.posts` and the
`posts` table of any other schema.

For an entry that tests a column's null or boolean state (`col IS [NOT] NULL`,
`col = true` or `false`, `col <> true` or `false`, `col IS [NOT] TRUE` or
`FALSE`, `NOT col`, `col`), an `UPDATE` or `DELETE` is reported only when its
statement never names the column. A quoted name matches with its case. Any other
entry, such as `status = 'ready'`, needs its text in the write's own `WHERE` or
`JOIN ON`. `ON CONFLICT DO UPDATE` is not checked. Naming the column anywhere
clears the write: `SET`, `WHERE`, `RETURNING`, a subquery, a derived table or a
`WITH` item. A string or a comment that spells the name does not count. To fix a
finding, add the predicate; if the write is meant to reach those rows too, say
so with a suppression and a reason.

Limit: the rule does not judge how the column is used, so these pass although
they can reach the wrong rows: `SET deleted_at = now() WHERE id = $1`,
`deleted_at IS NULL` on another table, one arm of an `OR`, and `RETURNING
deleted_at`.

In a `SELECT`, an equality never satisfies a `require: ["col IS NULL"]` entry. `col = $1`,
`col IN (...)`, and `col = ANY(...)` match only rows where `col` is not NULL,
which are exactly the rows `col IS NULL` excludes (for example soft-deleted or
archived rows), so accepting them would let a query read the guarded rows.
The finding stays, and its message points at the fix: if the query
intentionally reads those rows (the inverse of the live-row filter), use
`requireColumns: [col]` (any equality or comparison constrains the column) in
place of the `IS NULL` text, or suppress that statement with a reason.

`relations[].requireColumns` applies to every base-table instance in SELECT
(including subqueries and CTE bodies), UPDATE, DELETE, and the SELECT of
`INSERT … SELECT`. Supported `TABLE` set-operation arms count as reads of
their named relation, including nested queries in UPDATE and DELETE expressions;
for example, `SELECT id FROM safe UNION ALL TABLE topics`
still requires configured predicates on `topics`. A column counts as constrained
when a top-level AND
conjunct is an equality, comparison, `IN`, `= ANY`, or `BETWEEN` on that
column. Self-referential `IN` lists do not constrain a column. `OR` counts only when every branch constrains it. `IS NULL`,
`IS NOT NULL`, `<>`, and `LIKE` do not. Before catalog resolution,
determinable derived-table projections and declared positional aliases can
prove that a bare column in a top-level WHERE predicate belongs to a peer FROM
item. A predicate with that ownership is not unknown-owner uncertainty; bare
JOIN ... ON columns remain conservative. An `UNNEST` output built only from
constant or parameter array expressions is independent, so a qualified
equality against it can constrain the required column. Row references and
opaque expressions in the array inputs keep the output row-dependent, and a
comparison whose other side may be row-dependent, such as a lateral output,
remains uncertain. Otherwise an
unqualified name in a join counts only when the schema catalog shows no other
FROM relation has that column.
`requireColumns` matches identifiers case-sensitively: write lowercase names
unquoted (such as `key`) and mixed-case or uppercase names double-quoted (such
as `'"Key"'` or `'"tenantId"'`). Unquoted entries containing uppercase letters
(such as `tenantId`) fail configuration validation instead of silently folding
to lowercase. Names containing punctuation or spaces also require SQL
identifier quotes, even when the name is lowercase. To continue requiring the
column declared as `"tenant.id"`, change the YAML list entry from
`'tenant.id'` to `'"tenant.id"'`.

`partitionKeys: require` checks each instance whose catalog table is a
partitioned table. Every column of the partition key must be constrained;
a column keeps that role with a `COLLATE` or operator class, as in
`name COLLATE "C" text_pattern_ops`.

In both saved catalogs and migration replay, constrain the key on every
page. Appending `AND id < $2` only when a cursor exists leaves the first
page unconstrained. Likewise, `$2::uuid IS NULL OR id > $2` admits every
key when the cursor is null. A CTE or `FOR UPDATE` does not change this
requirement. For a first page that uses equality on a different column
and a `LIMIT`, see [bounded index probes](#bounded-index-probes). A saved
catalog can prove that exception even when replay cannot.

The rule skips the partition-key requirement for range-partitioned tables
whose only direct child is known to be a `DEFAULT` leaf. With one leaf there
are no sibling partitions to prune. Migration replay derives this
from declared partitions, and a saved catalog supplies it as
`physicalPartition.defaultLeafOnly`. Explicit `relations` requirements still apply.
Remove the `allow` entry for an expression partition key when the sole DEFAULT
leaf exemption makes the entry stale.
After regenerating a catalog, run `check` with
`reportUnusedDisableDirectives: report`. An inline directive whose only
finding was cleared by the DEFAULT-leaf exemption now fails the check with
`unused-disable-directive`. Remove the directive once the audit confirms
it no longer suppresses a finding.

Expression partition keys are not guessed from queries: the rule reports one
catalog finding for that table, while column elements in a mixed key still require predicates. Missing partition keys produce a catalog finding. Tables in `partitionKeyExemptions` are
skipped. An exemption for a table that is not a partitioned catalog table is
stale. A relation may set `requireColumns` without `require`. MERGE is out of
scope.

## Options and defaults

The loader validates `sqlInclude` globs even when no relation filters are
configured. Each `relations` entry accepts only `table`, `require`, and
`requireColumns`.

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

`include` / `exclude` select source files (empty include means all files).
`sqlInclude` defaults to `**/*.sql`. `relations` defaults to `[]`. Each
relation's `require` and `requireColumns` default to `[]`. An empty
`requireColumns` string is a configuration error.
Set `partitionKeys: require` to check keys from migration replay. Configure
`postgresCatalog.sqlInclude` or project PostgreSQL `sqlInclude` for migration
DDL. `schemaCatalogPath` and a live connection (`--connection-env` on the CLI,
`connectionEnv` in Node) are optional sources of evidence. The bounded-probe
exception needs observed index validity. If partition evidence is unavailable,
the rule warns and still checks any configured `relations` requirements.
See [optional schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

`partitionKeys` defaults to `off` (`require` or `off`; any other
value is a configuration error). `partitionKeyExemptions` defaults to `[]`;
an empty table, an empty reason, or a duplicate table is a configuration
error. `allow` defaults to `[]` and suppresses catalog findings by object ref
(`table:<name>`); an invalid object reference, an empty reason, or a duplicate object is
a configuration error, and an unmatched entry is reported stale.
`unanalyzableSql` defaults to `fail` (`fail`, `ignore`, or `advise`; other values are a
configuration error). `importSpecifier` has no default.
`executorNames` defaults to `[query, read, write]` only when `importSpecifier` is configured.

### Executor configuration

Omitting `importSpecifier`, `executorNames`, and `extraExecutorNames` is a configuration error. `extraExecutorNames` alone selects `[query, read, write]` plus those extras.
Set `importSpecifier` to your database module or list `executorNames` explicitly.
Use `executorNames: []` without a module to select no executor calls and retain
SQL-file/native-SQL analysis where supported.

| Option                         | Default                                                      | Behavior                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------ | ------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `importSpecifier`              | Empty                                                        | Set to the module that originally exports the named executor.                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `executorNames`                | Empty without a module; `[query, read, write]` with a module | Without a module, only explicitly listed names match named imports from any module.                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `executorFactoryNames`         | Empty                                                        | Named imports (from `importSpecifier`, a relative path that resolves into that package, or any module when it is empty) whose call result bound with `const`, `let`, `using`, or `await using` is an executor inside the declaring block.                                                                                                                                                                                                                                                                                    |
| `executorTypeNames`            | Empty                                                        | Imported type names (`import type` or inline `type` specifiers) from `importSpecifier`, a relative path that resolves into that package, or any module when it is empty, whose annotated parameters, including optional and inline-destructured ones, are executors inside the declaring function.                                                                                                                                                                                                                           |
| `trustedSqlTags`               | Empty                                                        | Named imports of `name` from `module`, or a subpath of `module`, are parameterized SQL tags. A renamed local binding is trusted. A default import is not. A shadowed or rebound local fails closed. The same name from another module, or a sibling prefix such as `@example/dbx`, stays untrusted.                                                                                                                                                                                                                          |
| `reportUnmatchedExecutorNames` | `false`                                                      | Opt in to one finding per `executorFactoryNames` / `executorTypeNames` entry that none of the files this rule scans imports from `importSpecifier`, its subpaths, or a relative path that resolves into that package, and that does not appear as a call target or type name in any scanned C# or Swift file (a typo or a wrong module silently disables checking). Reported against the config file, so line suppression does not apply; remove the entry or leave this off to silence it. Rust rule only. See Reporting unmatched names. |

`executorFactoryNames` and `executorTypeNames` add scoped executors: `tx` in
`await using tx = await openTransaction()` or `run` in `run: TxExecutor` is scanned
only inside the block or function that declares it, and a same-named identifier
elsewhere is not. Matching is by configuration only, both default to empty, and
neither counts as executor selection: still set `importSpecifier`, `executorNames`, or `extraExecutorNames`.
With `importSpecifier` set, these two options also match imports from its subpaths
(`@example/db/types` for `@example/db`) but not sibling packages such as
`@example/dbx`. A relative import (`../transaction`) matches only when the resolved
file is inside the package `importSpecifier` resolves to; a same-named import outside
that package does not. If the package root cannot be determined, relative imports do
not match. For TypeScript and JavaScript, set `executorNames` to the original
export names in `importSpecifier`. Named imports follow re-exports by default,
including renames, path aliases, chains and separate import/export statements.
A local function, wrapper or unrelated export does not match. An explicit export
takes precedence over `export *`. If a star can supply the configured executor
but another source could supply the same name, the call is unanalyzable.
Use an explicit named re-export to resolve the ambiguity.

A nullable typed local also selects each `.query` call after one unconditional
assignment in the same executing block, at both `low` and `max` effort:

```ts
import type { PoolClient } from 'db-lib/types';
let client: PoolClient | undefined;
try {
  client = await pool.connect();
  await client.query('UPDATE items SET a=1 WHERE id=$1', [id]);
} finally {
  client?.release();
}
```

Configure `importSpecifier: db-lib` and `executorTypeNames: [PoolClient]` for this
example. `Pool | undefined` and nullable `null` unions work the same way when
that imported type is configured. An optional call on that receiver,
`client?.query(...)` or `pool?.query(...)`, is checked the same way after the
assignment: a missing required column is a finding, and a query that names the
column is clear. `client?.release()` is not a query. Every recovered query
still undergoes the configured relation checks; the annotation does not waive a
required predicate.
An untyped local, a typed object initialized or assigned a fake `query` method
(even through a TypeScript cast), literal or array assignments, competing
assignments, a write from a nested function, and reads before assignment or outside
the assigning block retain an unanalyzable result. Rewrite these as an immutable
configured factory result or a configured typed parameter to make ownership
explicit. The existing disable directives also apply to these calls. A configured
callable executor type also accepts a delayed function or arrow assignment followed
by direct calls such as `execute(sql, binds)`.

Omitting `importSpecifier`, `executorNames`, and `extraExecutorNames` is a configuration error. Set `executorNames: []` without
`importSpecifier` to explicitly skip executor calls (including `.query`).
A configured module enables `.query` only for proven executor receivers.
Explicit `executorNames: [query]` without a module enables broad member matching.
A configured module also recognizes
its transaction helpers. Native SQL and recovered SQL-builder fragments retain
their existing scopes.

### Executor SQL built by helpers

[How helper-built SQL affects predicate checks](postgres-required-predicates-helpers.md)

## Valid example

This catalog makes `events.account_id` a partition key; `orders.account_id`
is required by `relations` and `topics` needs the textual predicate:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "topics": {
      "columns": {
        "id": {"dataType": "uuid"},
        "parent_id": {"dataType": "uuid", "nullable": true}
      }
    },
    "events": {
      "relationKind": "partitioned table",
      "physicalPartition": {"key": "RANGE (account_id)"},
      "columns": {
        "id": {"dataType": "uuid"},
        "account_id": {"dataType": "uuid"},
        "kind": {"dataType": "text"}
      }
    },
    "orders": {
      "columns": {
        "id": {"dataType": "uuid"},
        "account_id": {"dataType": "uuid"},
        "status": {"dataType": "text"}
      }
    }
  }
}
```

```sql
-- db/queries.sql
SELECT id FROM topics WHERE parent_id IS NOT NULL AND id = $1;
SELECT id FROM events WHERE account_id = $1;
SELECT id FROM events WHERE account_id = ANY($1::uuid[]) AND kind = 'login';
UPDATE orders SET status = 'paid' WHERE account_id = $1 AND id = $2;
```

Parenthesized joins follow the same rules as top-level joins. An alias on
the result takes effect after the join's own `ON` condition.

For `requireColumns`, an inner join on
`(r.tenant_id, r.id) = (o.tenant_id, o.id)` constrains `r.tenant_id` just
as the two scalar equalities joined by `AND` do. Either operand can come
first. The rule pairs equal-length tuples by position and credits only
same-named columns qualified by distinct, identifiable sources on opposite
sides. Swapping just the right columns loses that proof. This applies to
direct equality and `AND` conjuncts, excluding outer joins, disjunctions
and other comparison operators.

`INNER JOIN` `ON` predicates constrain both sides. Outer-join `ON` predicates count only for the non-preserved side; `FULL JOIN` does not constrain either side.
A schema-qualified `public.events` matches `events`. A CTE named `events` is
not the partitioned table. Quoted CTE and column names preserve their case; all sibling recursive CTE names are visible inside every body. Non-recursive bodies see only earlier CTE aliases; schema-qualified physical relations remain checked. Nested reads in query expressions, VALUES, RETURNING, and data-modifying CTEs are checked.

## Counterexample

Use the same catalog to check all three requirements:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "topics": {
      "columns": {
        "id": {"dataType": "uuid"},
        "parent_id": {"dataType": "uuid", "nullable": true}
      }
    },
    "events": {
      "relationKind": "partitioned table",
      "physicalPartition": {"key": "RANGE (account_id)"},
      "columns": {
        "id": {"dataType": "uuid"},
        "account_id": {"dataType": "uuid"},
        "kind": {"dataType": "text"}
      }
    },
    "orders": {
      "columns": {
        "id": {"dataType": "uuid"},
        "account_id": {"dataType": "uuid"},
        "status": {"dataType": "text"}
      }
    }
  }
}
```

```sql
-- db/queries.sql
SELECT id FROM topics WHERE id = $1;
SELECT id FROM events WHERE kind = 'login';
DELETE FROM orders WHERE id = $1;
```

## Fix

Add the required predicate or a comparison, `IN`, `= ANY`, or `BETWEEN` on
the required column. For a partition key, constrain every key column or add a
`partitionKeyExemptions` entry with a reason. For an expression partition key,
add that exemption instead of a query predicate.

## Analysis

Raw SQL parse failures retain each failing statement's first code token. Separate
statements produce separate findings, and a `no-mistakes-disable-next-line`
directive immediately above one statement suppresses that failure independently.
Successfully parsed sibling statements remain analyzable.

### Effort

`max` is the default and preserves full helper, builder, alias, and finite-alternative
analysis. `low` checks SQL visible at a configured executor call as a string literal,
an interpolation-free template literal, a configured SQL bind template, or one
immutable local `const`. It also uses the bounded typed/local/imported helper
recovery described in [bounded low-effort SQL helpers](../docs/postgres-facts/low-helper-recovery.md):
supported helpers may transport SQL and configured executors, compose finite
alternatives, and use fresh configured builders. Bind values in supported SQL
templates are treated as values, not SQL text. Findings retain the physical SQL
locations. Schema-catalog checks and SQL files selected by `sqlInclude` keep their
existing behavior at both efforts.
Opaque method calls in a helper's throwing guard are not assumed inert; they
retain the caller's unanalyzable diagnostic. Move such validation outside the
SQL-producing helper or use a source-visible supported condition.

At `max`, an ordinary template can insert finite literal-string returns of an
exact same-file helper, including a switch whose default calls a resolved
source-visible throwing helper. For example,
``SELECT id FROM ${table(family)} WHERE id = $1`` is checked for every proven
table name. A returning default, unresolved thrower, or helper alias keeps
the query unanalyzable. Tagged substitutions remain bound values.

Use `effort: max` to analyze shapes outside the bounded low subset. The default
remains `max`.

Low does not infer SQL through a namespace-member value: `query(queries.list)`
remains unanalyzable even when `queries.list` is a literal constant. Pass a direct
literal or a local `const` initialized to a literal, or use `effort: max` for
namespace-constant inference. A namespace-member executor such as
`db.query('SELECT id FROM orders')` remains eligible when configured; this limit
applies to the SQL value, not the executor binding.

### Unanalyzable inputs

Inputs this rule cannot prove are never treated as clean; they follow `options.unanalyzable`.

- At either effort, SQL that fails to parse follows `options.unanalyzable`; successfully parsed sibling statements remain checked. At low, executor calls also follow this policy when their SQL is dynamic or outside the supported literal, one-const, configured-template, or bounded helper shapes. This includes unresolved or ambiguous helpers, unsupported mutations or aliases, and exhausted helper/alternative/work/size bounds. Max retains its existing behavior for these inputs, including the 16-alternative cap. Selected `.sql` files retain their existing parse-failure behavior at both efforts. Inputs the rule cannot prove are never treated as clean:
  - `report` (default): fails as a finding, e.g. `executed SQL is not statically recoverable for required predicates; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore` or `SQL could not be analyzed for required predicates`.
  - `advise`: a non-failing advisory with the same reason.
  - `ignore`: omitted.

  Definite violations remain findings under every policy, including `ignore`; a known missing predicate found on one helper path is not hidden by an uncertain sibling path. The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore` keep their names. Low may report uncertainty that max resolves, so compare definite findings separately from residual diagnostics.


Native SQL parse failures selected by this rule remain visible as non-failing
advisories under `unanalyzableSql: advise`, including when no executor calls
are selected. Valid sibling statements still receive ordinary rule findings.

An unanalyzable diagnostic can point to a cursor query or another unresolved
action inside a PL/pgSQL `DO` block. Query facts recovered from other statements
in that block remain available to the rule.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

SQL findings honor `no-mistakes-disable-next-line postgres-required-predicates`,
`no-mistakes-disable-line`, and `no-mistakes-disable-file`. Catalog findings
(expression partition keys) have no source line to comment, so suppress them
with `allow: [{object, reason}]`, for example `object: table:events`. For a qualified catalog name use its full object ref, such as `table:public.events`. SQL findings use each relation occurrence’s host-file line. For SQL recovered from a helper in another module, the finding is reported in that module at the helper's line, so a directive there suppresses it.

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

## Related rules

[`postgres-sql-shape-policy`](postgres-sql-shape-policy.md) bans correlated
`EXISTS` set operations; [`postgres-idempotent-insert`](postgres-idempotent-insert.md)
covers replay-safe INSERT.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. Entries outside the checked scope stay silent;
uncertain or partial selector coverage cannot prove staleness. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

### Stale SQL suppressions

Aggregate `check` audits `no-mistakes-disable-next-line` comments inside
statically recovered executor SQL, as well as native SQL and host comments.
When the statement becomes accepted, remove its stale directive; otherwise
`unused-disable-directive` identifies the physical comment line. A directive
that still suppresses a finding remains used. Unexecuted SQL examples are not
executor SQL. See [suppression hygiene](../docs/configuration/suppressions.md).

## Invalid UTF-8

Source text this rule reads, including standalone SQL, is decoded lossily, so a stray byte does not drop the file or replace it with an encoding failure. Other read errors contribute no source text. `unanalyzableSql` still applies to SQL the statement pass cannot parse.

## Migrations that declare no table

`partition keys were not checked: replaying the migrations ... proves no table` is one finding
for the whole rule, on the rule's config entry. It appears when `partitionKeys: require` is set and a statement reads, updates, or deletes a table,
but neither the replayed migrations nor a selected file declares a table (a
temporary table does not count). Check that `postgresCatalog.sqlInclude` (or
the project's `postgres.sqlInclude`) matches the migrations that create the
tables, that those `CREATE TABLE` statements are unconditional, and that
`postgresCatalog.schema` names their schema. Otherwise set `schemaCatalogPath`.
`relations` requirements are still checked.

Suppress it with a `# no-mistakes-disable-next-line postgres-required-predicates: reason`
comment above the rule entry. A project with no migration setting, or a saved
catalog, never gets this finding.


To apply only `requireMatches` to selected outputs, use
[`postgresRequireMatches`](../postgres-source.md#check-selected-sql-variants).
