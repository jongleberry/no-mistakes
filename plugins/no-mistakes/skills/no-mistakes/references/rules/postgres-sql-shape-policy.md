# `postgres-sql-shape-policy`

<!-- cspell:ignore uuidv -->

## Setup

To ban SQL sleeps or another configured function family, enable
`postgres-sql-shape-policy` with `bannedShapes: [banned-function-call]` and a
nonempty `shapeOptions.bannedFunctionCall.functions` list. Calls in expressions,
CTEs, subqueries, and recoverable PL/pgSQL bodies use the same prepared facts.
Configure `trustedSqlTags` for custom named SQL tag imports.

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
module and called in scoped files.

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Ban configured PostgreSQL SQL shapes that the parser can prove. The default
shape is `correlated-exists-set-operation`: a correlated
`EXISTS (SELECT … UNION [ALL] / INTERSECT / EXCEPT …)`. Postgres cannot turn
that set-operation body into a nested loop join, so it rebuilds the whole set
once per outer row. An uncorrelated `EXISTS (… UNION …)` is planned once as an
InitPlan and is not this shape.

The rule consumes dual-source statement facts (`CheckFactPlan.postgres_dml`),
including recoverable SQL returned from builders and fragments appended to a
known SQL builder (a recovered SQL binding or a parameter typed
`SQLStatement`). Arbitrary `.append(...)` receivers are not SQL builders.
A string or empty template returned from a function declaration or a
variable-bound function is builder SQL only
when a same-file call reaches an executor argument, `.append` on a known SQL
builder, or a trusted SQL tag interpolation. Another same-file function that
returns that call counts. A return that is itself a trusted tag, known builder,
or `.append` chain stays builder SQL. Calls use their lexical binding, including
bound named function expressions and awaited calls; a shadowed name does not
reach an outer function's return.
This reachability filter is same-file only. Imported helpers use the existing
cross-file recovery path.
Returns from methods and function-valued object or class properties are kept
conservatively when they have no known callable binding, along with helpers
they return. Generic anonymous callbacks remain excluded. This preserves findings
for `this.q()` and `helpers.h()`, but unused method/property bodies can also report. Use a named helper or a variable-bound
function when unused returns should be excluded.
Builder recovery honors the same trusted-tag and lexical-shadow rules as
executed SQL. Unresolved raw appended identifiers become a synthetic qualified
outer reference, so a builder that may append an outer column is conservatively
treated as possibly correlated. For complete alternatives, executed facts cover
a matching fragment only when its contributing append occurrence and physical
byte origins also match. Equal SQL produced at another source site remains
checked; non-enumerated calls retain the existing SQL-text and bind matching.
Every complete
SQL alternative of an executed
branching call is checked, up to 16 versions. A banned shape in one version,
such as `NOT IN (SELECT ...)`, is reported even when its sibling version uses
an allowed shape. Branch-fragment lines retain their suppression locations.
Inside a function, a `sql`-tagged constant appended conditionally is reported on the append line, so a disable comment belongs there.
At module top level, the finding is reported on the constant's SQL-token line, so a disable comment belongs there.
An executor-line suppression also covers findings from the append occurrences
that contributed to that execution. Another append occurrence that reuses the
same SQL constant or fragment remains checked, including when its findings
point to the same physical SQL token. A directive on that shared SQL token's
line suppresses the clause wherever it is reused.
Unparseable SQL or dynamic SQL without complete alternatives, including builder fragments, fails closed
unless `unanalyzableSql` is `ignore` or `advise`.
An unknown call receiving a mutable builder invalidates its complete SQL snapshots;
when evaluated in an `if` test, conditional test, or logical left operand, it
also clears the affected SQL prefix. Ordinary calls invalidate legacy SQL fields too.

```yaml
rules:
  - rule: postgres-sql-shape-policy
    scope: repository
    options:
      executorNames: []
      sqlInclude: ["**/*.sql"]
      bannedShapes:
        - correlated-exists-set-operation
        - not-in-subquery
        - count-for-existence
        - literal-limit
        - keyset-only-sweep
      shapeOptions:
        literalLimit:
          allowedValues: [1]
        keysetOnlySweep:
          nonSelectivePredicates: ["deleted_at IS NULL"]
          ignoreTables: []
      unanalyzableSql: fail
```

`sqlInclude` defaults to `**/*.sql`. `bannedShapes` defaults to
`[correlated-exists-set-operation]`. `not-in-subquery`, `count-for-existence`,
`literal-limit`, `keyset-only-sweep`, `updated-at-sweep`, `banned-function-call`, `noop-upsert`,
`self-assignment-update`, `constant-materialized-cte`, `count-boolean-expression`,
`disjoint-target-or`, `vacuous-not-null-or`, `upsert-overwrites-all`,
`union-arm-per-item`, and `lookup-insert-before-read` are opt-in.
Numeric digit separators in literal limits are decoded (`LIMIT 1_000` is
`LIMIT 1000`). Unknown `bannedShapes` values are a configuration error.
`unanalyzableSql` defaults to `fail` (`fail`, `ignore`, or `advise`;
other values are a configuration error).
`importSpecifier` has no default; `executorNames` defaults to `[query, read, write]` only when `importSpecifier` is configured.

A `banned-function-call` entry can set `clauses: [select-list]` to match
projection expressions or `clauses: [cte]` to match calls inside the
body of any common table expression, including nested queries in that
body. To keep volatile bounds out of CTEs, configure
`{name: clock_timestamp, clauses: [cte]}` and move the bound computation
into the caller or a suitable `STABLE` helper.

## Banned function calls

See [Banned function calls](postgres-sql-shape-policy-banned-functions.md).

## Correlated EXISTS examples

See [Correlated EXISTS examples](postgres-sql-shape-policy-correlated-exists.md).

## Why and when

Use this rule when correlated `EXISTS (… UNION …)` has caused per-outer-row
set-operation scans, and you want a fail-closed shape ban instead of a
table-specific allowlist.

## What it catches/requires

When `correlated-exists-set-operation` is banned, an `EXISTS` whose subquery
is a set operation is a finding when a qualified `table.column` in that
subquery names a relation that is not local to the subquery's FROM/WITH
(including SELECT-list and HAVING `EXISTS`). Set operations nested inside a
derived-table `FROM` of the `EXISTS` subquery are not this shape.

When `not-in-subquery` is banned, `NOT IN (SELECT …)` and
`NOT (… IN (SELECT …))` are findings. `NOT IN` of a value list and `IN (SELECT …)`
are not. When `count-for-existence` is banned, a built-in `COUNT(*)` compared
with 0 or 1 to test existence is a finding: `> 0`, `>= 1`, `<> 0`, `!= 0`,
`= 0`, `< 1`, `<= 0`, and the mirrored forms. The count may be a scalar
subquery with no `GROUP BY`, or a bare `COUNT(*)` in a SELECT list, WHERE, or
HAVING of a query with no `GROUP BY`.
Grouped `HAVING COUNT(*) > 0` and comparisons with any other number are not
findings. Lowercase quoted built-ins (`"count"` or `pg_catalog."count"`) are
recognized; quoted uppercase or custom-schema functions are excluded.

Correlation is a syntax heuristic: only qualified references count, an
aliased inner relation hides its base name, `schema.table.col` uses the table
component, UNION branches share one local-name set, and nested subquery
scopes are not tracked.

## Options and defaults

The loader rejects unknown keys in `shapeOptions` and its nested option records.
Use `allowedValues` to configure exceptions for `literalLimit`.

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).
For a dynamic executor argument, a recovered fragment can still establish
`not-in-subquery`, `count-for-existence`, or `banned-function-call`. For example,
an intact ` AND id NOT IN (SELECT id FROM retired_entries)` suffix is checked
after an opaque string append, where the leading space separates the SQL
tokens. A whole append that starts with a function name needs a proven
boundary, such as the opening parenthesis in `SELECT (`. Before rewriting
`NOT IN` as a correlated
`NOT EXISTS`, check the nullability of both compared values. `NOT IN` can
filter rows when the subquery returns NULL, while `NOT EXISTS` with an
equality predicate can keep those rows. Preserve the intended NULL behavior.

`include` / `exclude` select source files (empty include means all files).
`sqlInclude` defaults to `**/*.sql`. `bannedShapes` defaults to
`[correlated-exists-set-operation]`. Also accepted, and off unless listed:
`not-in-subquery`, `count-for-existence`, `literal-limit`, `keyset-only-sweep`,
`updated-at-sweep`, `banned-function-call`, `noop-upsert`, `self-assignment-update`,
`constant-materialized-cte`, `count-boolean-expression`,
`disjoint-target-or`, `vacuous-not-null-or`, `upsert-overwrites-all`,
`union-arm-per-item`, and `lookup-insert-before-read`.
`lookupTables` is required when `lookup-insert-before-read` is enabled. Each
entry names a relation as written in the SQL, such as `public.event_types`.
Unknown `bannedShapes` values are a configuration error. `unanalyzableSql` defaults to `fail` (`fail`, `ignore`, or `advise`;
other values are a configuration error). `importSpecifier` has no default. `executorNames` defaults to `[query, read, write]` only when `importSpecifier` is configured.

### Executor configuration

See [Executor configuration](postgres-sql-shape-policy-executors.md).

## Bounded iteration shapes

See [Bounded iteration shapes](postgres-sql-shape-policy-bounded-iteration.md).

## Valid example

```sql
SELECT 1 WHERE EXISTS (
  SELECT 1 FROM topics WHERE id = $1
  UNION ALL
  SELECT 1 FROM topics WHERE id = $1
);
```

```sql
SELECT id FROM accounts a WHERE NOT EXISTS (SELECT 1 FROM bans b WHERE b.account_id = a.id);
```

```sql
SELECT id FROM accounts WHERE id NOT IN (1, 2, 3);
```

```sql
SELECT account_id FROM orders GROUP BY account_id HAVING COUNT(*) > 0;
```

## Counterexample

```sql
SELECT 1 FROM posts
WHERE EXISTS (
  SELECT 1 FROM topics WHERE topics.post_id = posts.id
  UNION ALL
  SELECT 1 FROM tags WHERE tags.post_id = posts.id
);
```

```sql
SELECT id FROM accounts WHERE id NOT IN (SELECT account_id FROM bans);
```

```sql
SELECT COUNT(*) > 0 AS has_orders FROM orders WHERE account_id = $1;
```

## Fix

Rewrite so the set operation is not inside a correlated `EXISTS`: test
`IN (SELECT … FROM (<set-operation>) alias)` or use one restricted subquery.
Replace `NOT IN (SELECT …)` and a `COUNT(*)` compared with 0 or 1 with
`NOT EXISTS (SELECT 1 FROM … WHERE …)` or `EXISTS (SELECT 1 FROM … WHERE …)`.

## Analysis

Raw SQL parse failures retain each failing statement's first code token. Separate
statements produce separate findings, and a `no-mistakes-disable-next-line`
directive immediately above one statement suppresses that failure independently.
Successfully parsed sibling statements remain analyzable.

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. At max it evaluates executor calls in TS/JS (helpers, builders, and up to 16 finite SQL alternatives per call) and SQL files selected by `sqlInclude`.

### Unanalyzable inputs

Use `options.unanalyzable` for SQL the rule cannot recover or parse.
For a parsed `COUNT`, both confirmed and possible boolean arguments stay
in findings under `report`, `advise`, and `ignore`. Pending DDL, ambiguous
search paths, and shadows with no column evidence can all leave the type
uncertain. Qualify the relation and supply its column types or set
`defaultSearchPath` to match the session. For a boolean predicate, use
`COUNT(*) FILTER (WHERE ...)` to count true values.

The rule can recover complete PostgreSQL utility commands without a statement AST. It still checks facts recovered from procedural bodies, such as function calls, and applies the configured policy to unresolved SQL.

- Inputs this rule cannot prove: executor calls whose SQL has no complete recovered alternative or exceeds the 16-alternative cap (for example `query(buildSql(filters))` with an unrecoverable helper), and SQL, embedded or in a `sqlInclude` file, that fails to parse. They follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. `executed SQL is not statically recoverable for shape policy; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore`. SQL that was read but does not parse gets `builder SQL could not be parsed for shape policy; rewrite it as parseable SQL, or set unanalyzableSql: ignore` in a builder, `loop-appended SQL could not be parsed on its own for shape policy; rewrite it as parseable SQL, or set unanalyzableSql: ignore` in a loop append, and `SQL could not be analyzed for shape policy` elsewhere.
  - `advise`: a non-failing advisory explaining what could not be read and how to fix it (using the rule's own sentences for unrecoverable or unparseable SQL, including native SQL parse failures). Raw residual reason codes remain in `sqlVerdicts[].residualReasons` when `--include-sql-verdicts` is passed.
  - `ignore`: omitted.

  Definite violations remain findings under every policy. The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore` keep their names.

Enable `noop-upsert` to flag an `ON CONFLICT (...) DO UPDATE` that copies
only the named conflict-key columns from the corresponding `EXCLUDED`
columns. For example, `ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.name`
can write another row version even when the value already matches. When
you only need the existing row, read it first and insert on a miss, with
a conflict fallback for a concurrent insert. Keep the update when it needs to
preserve the incoming spelling or representation. For example, `citext` and
nondeterministic collations can equate different spellings, and a `numeric`
key can equate values with different scales. The rule checks the
assignment syntax and does not infer how the arbiter compares stored values.
An upsert that updates a
non-key column such as `label = EXCLUDED.label` does not match this shape.

Enable `self-assignment-update` to flag a single-table `UPDATE` when every
assignment sets a column to itself, such as
`UPDATE batches SET total_rows = total_rows WHERE id = $1`. This still
writes a row version and can fire update triggers. Set the column you
intend to change. An assignment such as `total_rows = total_rows + 1`
changes the value and passes this check.

`constant-materialized-cte` flags a `MATERIALIZED` CTE such as
`WITH key AS MATERIALIZED (SELECT $1::uuid AS id)`. Refer to the bind
directly. A materialized CTE that reads a relation or can filter rows
passes this check.

`count-boolean-expression` flags `COUNT` of a provably boolean SQL
expression such as `COUNT(state = 'open')`. It counts both true and false
values. Use `COUNT(*) FILTER (WHERE state = 'open')` to count true values.
With migration or supplemental schema evidence, `COUNT(is_calibrated)` also reports when
the SELECT has one direct base table and the catalog resolves the argument to
a boolean column. The same check recognizes a table-qualified column or a
column qualified by the table alias, including in that SELECT's `ORDER BY`.
Set `options.defaultSearchPath: [analyst, public]` in the shared check
configuration for a role whose schema precedes public. Supply the actual
schema names in lookup order, expanding `$user` to the role name. This
applies to unqualified COUNT inputs at session start and after RESET or
SET DEFAULT. SET LOCAL lasts through its transaction. If an earlier schema
cannot be ruled out, qualify the relation or supply catalog evidence.
When a temporary relation can shadow the table, the catalog must prove that
an earlier search-path entry resolves to a permanent table. Ambiguous DDL
keeps a possible temporary name in scope until its identity is known.
Joins, CTE references, derived tables, column-renaming
aliases, and `COUNT(DISTINCT ...)` are outside this check.
Without catalog evidence, the rule uses syntactic type evidence such as a
comparison or an explicit boolean cast. When catalog-backed checks are split
from static checks, an application that enables this shape and sets
`schemaCatalogPath` matches `requires:schemaCatalogPath`.
When the same SQL glob selects migrations and queries, a bare column counts
as boolean only if replay established its current boolean type in an earlier
file or on an earlier line. A later type change cannot prove the earlier type.
The current table and column names must also predate the query. For an
explicit search path the first schema selects the candidate. Pending DDL can change the type visible to a query.
For example, after `ALTER COLUMN active TYPE external_flag` in a transaction,
`COUNT(active)` can include false values if replay cannot establish the custom
type. The finding asks you to verify the type before counting.

With `defaultSearchPath: [analyst, public]`, an inventory can establish that
`analyst.items` exists without describing its columns. In that case,
`SELECT COUNT(active) FROM items` reports an uncertain type. A later
`public.items` cannot supply that type. Qualify the intended table or provide
its column metadata. A proven integer column passes.

With the default search path, replay now reports a definite finding when
a table created or renamed before the query supplies a boolean column,
even if a later view takes the same name. For example, `COUNT(active)`
on `replaced_flags` counts both true and false values before the table is
dropped. A replacement view that exposes `1 AS active` leaves the earlier
finding intact. Counting that integer after the replacement passes.


The check follows inheritance and partition links for recursive changes.
Unrelated changes in a different known schema leave the read eligible.
Rollback restores the prior evidence, including at a savepoint.
`SET search_path TO DEFAULT` restores the same lookup as `RESET search_path`.
Copied and inherited columns begin at the destination declaration.
Explicit boolean expressions work independently of replay.

The finding target is taken from the enabled `bannedShapes`.

Native SQL parse failures selected by this rule remain visible as non-failing
advisories under `unanalyzableSql: advise`, including when no executor calls
are selected. Valid sibling statements still receive ordinary rule findings.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Use `no-mistakes-disable-next-line postgres-sql-shape-policy` immediately
before the finding, or `no-mistakes-disable-line` on that line; use the file
directive only for an intentional exception.

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

## Related rules

[`postgres-required-predicates`](postgres-required-predicates.md) requires
relation filters; [`postgres-idempotent-insert`](postgres-idempotent-insert.md)
covers replay-safe INSERT.

See [additional shape coverage](postgres-sql-shape-policy-coverage.md).

`shapeOptions.keysetOnlySweep.ignoreTables` entries count as used only when they
suppress a `keyset-only-sweep` finding. Every matching spelling counts, including
overlapping qualified and unqualified names. An entry that only matches selective
queries is stale: remove it when `unused-allow-entry` identifies its configuration
location. Auditing requires the shape to be enabled and the whole applicable file
scope to be analyzed. Partial file requests, unresolved low-effort analysis, SQL parse failures,
and unrecoverable executed or builder SQL cannot prove an entry stale. A requested
low effort that falls back to the full `max` analysis can establish complete scope.

## Invalid UTF-8

Source text this rule reads, including standalone SQL, is decoded lossily, so a stray byte does not drop the file or replace it with an encoding failure. Other read errors contribute no source text. `unanalyzableSql` still applies to SQL the statement pass cannot parse.

## Catalog-backed predicates

These shapes use nullability, foreign keys, and other schema facts from
`postgresCatalog.sqlInclude` or project PostgreSQL `sqlInclude`.
A saved `schemaCatalogPath` or a live connection can supplement unknown facts.
When evidence is unavailable, the affected shapes skip with a warning and
syntax-only shapes still run.
[Optional schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)

- `disjoint-target-or` flags a single-relation `WHERE` disjunction when
  every arm compares the same parameter with a distinct column and each
  column has a validated single-column foreign key to a different table.
  Verify whether the input is intended to match both referenced tables.
- `vacuous-not-null-or` advises removing an `IS NULL` arm from a
  single-relation `WHERE` disjunction when the catalog proves the column
  is a non-nullable scalar or array. Row-valued columns have different
  null-test semantics. An unresolved relation or column, or an unverified
  type, produces a non-failing advisory.
- `upsert-overwrites-all` advises reviewing an upsert that copies each
  explicitly inserted non-key column from its matching `EXCLUDED` column.
  The check uses the INSERT target column list, including for sources that
  use `SELECT *` or `UNION`.
  Update the fields the writer owns, or record whole-row ownership by
  adding a nonempty reason under `upsertOverwriteReasons` keyed by the
  catalog's schema-qualified table name. For example,
  `upsertOverwriteReasons: { public.events: The event ingestion process owns the entire row. }`.

### Disjunctions across foreign-key targets

Suppose `events.user_id` references `users.id` and `events.item_id`
references `items.id`. The first query reuses the same parameter across
those two targets. The second uses separate inputs and passes this check.

```sql
SELECT id FROM events WHERE user_id = $1 OR item_id = $1;
SELECT id FROM events WHERE user_id = $1 OR item_id = $2;
```

When the inputs identify different entities, bind each ID to its own
parameter as in the second query. If the same ID is deliberately searched
across both targets, keep the query and document that intent with a
suppression.

Migration replay can still check a relation's proven foreign keys when an
unrelated relation is affected by a conditional migration. In that case,
`check` reports a warning about the limited schema evidence alongside
any finding. Two columns that reference the same target table pass this
shape check even when both compare to the same parameter.

### Vacuous null tests

If `events.user_id` is a `NOT NULL` UUID and `reviewer_id` is nullable,
the first query gets an advisory. The second can match rows without a
reviewer, so its null test stays.

```sql
SELECT id FROM events WHERE user_id IS NULL OR item_id = $1;
SELECT id FROM events WHERE reviewer_id IS NULL OR item_id = $1;
```

Remove the impossible arm from the first query.

```sql
SELECT id FROM events WHERE item_id = $1;
```

### UNION ALL per item

Enable `union-arm-per-item` in `bannedShapes` to flag a TypeScript
`for…of` over a runtime parameter when the loop appends a SQL
`UNION ALL` arm to an outer builder that reaches a configured executor.
Use `= ANY($1)` for a shared filter when duplicate inputs do not matter.
Use `unnest($1) CROSS JOIN LATERAL` to preserve duplicate occurrences
or run a subquery for each item.
A single query with an array bind needs no append loop.

A `UNION ALL` anywhere along the top-level set-operation chain counts, so
`UNION ALL SELECT 1 EXCEPT SELECT 2` is flagged. A `UNION ALL` inside a
subquery does not.

Appends in a loop that feed the same executor are read as one statement,
so `append(' UNION ALL SELECT ')` followed by ``append(sql`${id}`)`` is flagged,
and a split append with no `UNION ALL` is not reported as unresolved. An
append of only whitespace, such as `append(' ')` or `append('')`, adds no
SQL and is ignored.

A loop append that reaches an executor but whose SQL cannot be recovered
or parsed follows `unanalyzableSql`. This covers an argument that is a plain
variable or an unresolved call, such as `statement.append(arm)`. For SQL that
was read in full but does not parse on its own, the message says so: rewrite
the appended SQL. An append with an unresolved `${...}` or an unread branch was
read only in part, so it gets the message for SQL that cannot be recovered.

A `no-mistakes-disable-next-line` directive on the executor call
suppresses the finding when every executor that consumes the append is
suppressed. A directive on the append line also suppresses it.

The check follows the builder the loop appends to, so it does not cover
an alias of the builder or of the iterable declared inside the loop, or a
builder returned by an imported factory. Append to the original builder
variable instead.

### Lookup inserts before reads

Enable `lookup-insert-before-read` in `bannedShapes` and list the lookup
relations in `lookupTables`, using the table names as written in the SQL
such as `public.event_types`.

```yaml
rules:
  - rule: postgres-sql-shape-policy
    scope: repository
    options:
      importSpecifier: "@example/db"
      bannedShapes: [lookup-insert-before-read]
      lookupTables: [public.event_types]
```

The check flags an awaited singleton
`INSERT ... ON CONFLICT (key) DO NOTHING RETURNING id` when the next SQL call
in the same TypeScript function is an awaited `SELECT id` that filters on the
same stable key. The read must be the very next SQL call and use the same
callee name. The rule does not track receiver bindings: two executors that
share a callee name (for example `primary.query` and `replica.query` with an
empty `importSpecifier`) can match. A read after an intervening SQL call,
including one that wraps the insert in its bind array, is not matched. The read may end in `LIMIT 1`, which does not change a singleton
lookup; any other limit, an offset, `FETCH`, a join, or a lock clause is not
matched. A key is stable when it is a literal, an unmodified parameter, or an
object member that is not assigned, updated, or deleted between the two calls.

```ts
// Flagged: inserts before reading the same key.
await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
const row = await query('SELECT id FROM public.event_types WHERE name = $1', [name])

// Accepted: reads first and inserts on a miss.
const found = await query('SELECT id FROM public.event_types WHERE name = $1', [name])
if (found.rows.length === 0) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
}
```

Read first and insert on a miss to avoid attempting a write for existing
keys. Keep the concurrent-insert fallback around the miss path. Suppress a
deliberate insert-first sequence with `no-mistakes-disable-next-line` on the
insert, as described under Suppression.

## Rust SQLx

For Rust at max effort, set `importSpecifier: sqlx`, list the SQLx functions in `executorNames`, and scope Rust paths with include and exclude.

## Migrations that declare no table

`table-dependent shapes were not checked: replaying the migrations ... proves no table` is one finding
for the whole rule, on the rule's config entry. It appears when an enabled `count-boolean-expression`, `updated-at-sweep`, `disjoint-target-or`, `vacuous-not-null-or`, or `upsert-overwrites-all` shape meets a statement that needs its table,
but neither the replayed migrations nor a selected file declares a table (a
temporary table does not count). Check that `postgresCatalog.sqlInclude` (or
the project's `postgres.sqlInclude`) matches the migrations that create the
tables, that those `CREATE TABLE` statements are unconditional, and that
`postgresCatalog.schema` names their schema. Otherwise set `schemaCatalogPath`.
Shapes that read no table are still checked.

Suppress it with a `# no-mistakes-disable-next-line postgres-sql-shape-policy: reason`
comment above the rule entry. A project with no migration setting, or a saved
catalog, never gets this finding.
