# `postgres-no-generated-column-writes`

The rule checks writes in SQL files and in JavaScript and TypeScript
executor calls. At maximum effort it also checks Rust calls through
configured SQLx executors. Use `include` to select writes and `sqlInclude`
to select schema definitions.

For Rust at max effort, set `importSpecifier: sqlx`, list SQLx functions in `executorNames`, and select Rust paths with `include` and `exclude`.

After `ALTER TABLE public.items SET SCHEMA archive`, a write to the generated
`archive.items.created_at` can newly report. Omit the assignment and update
the source column to let PostgreSQL compute the value.

For positional `VALUES`, use bare `DEFAULT` in every row at a known generated
slot. Omit trigger-maintained columns with an explicit column list. If a
guarded drop can miss a table created on an ordered search path, qualify
the creation and write to resolve the uncertainty. `unanalyzableSql`
controls the uncertainty report independently of the generated write.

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

Set optional `schemaCatalogPath` or pass a live connection (`--connection-env`
or Node API `connectionEnv`) to use column order and generated-column metadata from
`postgres catalog` for application writes. The
catalog supplements migration SQL and supplies the baseline for existing tables
(see the [schema supplement guide](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)). Writes in
schema files that contain table DDL use the state immediately before each
write. Other writes use the state after replaying the selected schema files.
A catalog with a declared schema qualifies its bare table keys with that
schema. Each canonical table identity must appear once. If the catalog
omits its schema, a qualified write does not match that bare catalog entry.
If a non-temporary qualified write misses exact lookup and matches an
unqualified DDL table (with no catalog schema), a write that could assign a
tracked generated or trigger-maintained column is reported through
`unanalyzableSql`. Qualify the `CREATE TABLE`, supply `schemaCatalogPath` with
a schema, or set `unanalyzableSql: ignore`.

See [context and motivating cases](postgres-no-generated-column-writes-context.md).

## Why and when

Use this rule when PostgreSQL generated columns are maintained by the database
and application writes must not try to supply their computed values.

With `unanalyzable: error`, migration replay reports unresolved column evidence
and, when `triggerMaintainedColumns` is configured, unresolved trigger evidence.
Without a supplement, these gaps come from the write rule’s effective
`sqlInclude`. Separate repository migrations do not contribute gaps.

## What it catches/requires

`UPDATE`, `INSERT`, or `MERGE` statements must omit generated columns discovered
from migration SQL or listed in `extraGeneratedColumns`. The same statements
must omit columns listed in `triggerMaintainedColumns`, including
`ON CONFLICT DO UPDATE SET updated_at = orders.updated_at`. That assignment
looks like a no-op, but a `BEFORE UPDATE` trigger still fires and bumps the
column. TypeScript executor calls and included SQL files are both analyzed
where configured. A column that is both generated and listed uses the
generated-column message.
Catalogs use the final CREATE/ALTER/DROP table state in migration-file and
statement order, including statically recovered routine DDL. Dropping and
recreating a table replaces its generated status and positional column order.
Quoted column names retain their case: `normalized` and `"Normalized"` can be
distinct columns of one table.
Configured `triggerMaintainedColumns` names still match case-insensitively;
findings retain the matched SQL column's spelling.

## Options and defaults

Each `extraGeneratedColumns` entry accepts only `table` and `column`.

```yaml
rules:
  - rule: postgres-no-generated-column-writes
    scope: repository
    options:
      importSpecifier: "@app/db"
      sqlInclude: ["db/**/*.sql"]
      triggerMaintainedColumns: [updated_at]
```

The configured `importSpecifier` limits executor calls to proven receivers from
that module; `executorNames` selects calls on those receivers. There are no direct
`schema` or `embedded` options.

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

See [details](postgres-no-generated-column-writes-options.md).

## Valid example

```sql
-- db/schema.sql
CREATE TABLE items (
  id bigint PRIMARY KEY,
  note text,
  normalized_note text GENERATED ALWAYS AS (lower(note)) STORED
);
CREATE TABLE orders (id bigint PRIMARY KEY, status text, updated_at timestamptz);

-- db/write.sql
INSERT INTO items (id, note) VALUES ($1, $2);
```

## Counterexample

Run each counterexample independently in a SQL file under `db/`. Each includes
its own schema so a finding for one write cannot cover for the other.

```sql
CREATE TABLE items (
  id bigint PRIMARY KEY,
  note text,
  normalized_note text GENERATED ALWAYS AS (lower(note)) STORED
);
CREATE TABLE orders (id bigint PRIMARY KEY, status text, updated_at timestamptz);

UPDATE items SET normalized_note = 'override' WHERE id = $1;
```

With `triggerMaintainedColumns: [updated_at]`, this also fails:

```sql
CREATE TABLE items (
  id bigint PRIMARY KEY,
  note text,
  normalized_note text GENERATED ALWAYS AS (lower(note)) STORED
);
CREATE TABLE orders (id bigint PRIMARY KEY, status text, updated_at timestamptz);

UPDATE orders SET status = 'paid', updated_at = now() WHERE id = $1;
```

The finding says “do not write trigger-maintained column `orders.updated_at`;
it is listed in triggerMaintainedColumns, so the database sets it — remove it
from the INSERT/UPDATE”. An unknown configured name produces
“stale triggerMaintainedColumns entry: `updated_at` matches no column in schema SQL; remove the entry”.
Columns introduced by `ALTER TABLE ADD COLUMN` count as schema columns.
Raw SQL writes are reported separately at each statement's first code line,
so line suppressions apply to the statement containing the write.
Dollar signs inside unquoted identifiers do not start quoted SQL strings or
absorb subsequent statements.

## Fix

Omit `updated_at` from the trigger-maintained write and let its trigger set it:

```sql
UPDATE orders SET status = 'paid' WHERE id = $1;
```

Remove the generated column from the write and provide only source columns
from which PostgreSQL computes it. For an `unanalyzable` finding, make the
executed SQL statically recoverable or set `unanalyzableSql: ignore`.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. At max it evaluates executor calls in TS/JS (helpers, builders, and up to 16 finite SQL alternatives per call) and SQL files whose writes are checked. Two scopes apply: `sqlInclude` (default `**/*.sql` when unlocked; a locked empty project list stays empty) selects the schema inputs (table, column and trigger definitions) that establish which columns are generated, while `options.include` selects the query inputs whose writes are checked (when empty, the default DML paths apply).

### Unanalyzable inputs

Valid PostgreSQL can still be unsupported by this analyzer. When it cannot
recover statements such as `ALTER DEFAULT PRIVILEGES`, `CREATE PUBLICATION`,
or `REFRESH MATERIALIZED VIEW`, it diagnoses them under
`options.unanalyzable`. The
same diagnostic also catches rejected syntax such as `CREATE RECURSIVE VIEW`
without its required explicit column list; it reports missing analyzer facts,
not a PostgreSQL validity verdict.

Inputs this rule cannot prove are never treated as clean; they follow `options.unanalyzable`.

- Inputs this rule cannot prove: dynamic executor calls that could assign a generated or trigger-maintained column and cannot be ruled out. They follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. `executed SQL is not statically recoverable, so a write to a generated or trigger-maintained column cannot be ruled out`.
  - `advise`: a non-failing advisory explaining what could not be read and how to fix it (for example, the rule's unrecoverable SQL sentence for unreadable or fragmented SQL). The target is the subcheck (`generated-write`, or `trigger-maintained-write` when trigger columns are configured), not the report sentence. Raw residual reason codes remain in `sqlVerdicts[].residualReasons` when `--include-sql-verdicts` is passed.
  - `ignore`: omitted.

A positional `INSERT` or `MERGE` that omits its column list and supplies values into a catalogued table whose column order is unknown follows the same policy. `report` fails with target `unanalyzable` and asks for an explicit column list. `advise` uses subcheck `positional-column-order`. When SQL verdicts are collected, that insert still abstains on `generated-write` with `unknown-relation-or-write-width`, and `advise` records `positional-column-order` as well. For embedded SQL, generated-write and positional-column-order share the executor call span, so they are one advisory. `no-mistakes-disable-next-line` on that call suppresses it, including when the SQL text is a finite variant or an import declared on another line. The finding does not name a generated column. A named column list that omits those columns stays clean, as does a known order whose known value width stops before them. `INSERT ... DEFAULT VALUES` has no counted value width. Findings stay clean, because no generated column is named, and a collected SQL verdict abstains on `generated-write` with `unknown-relation-or-write-width`, including when the column order is known. A value list of width zero assigns no column, so findings stay clean. `INSERT INTO t VALUES ()` does not parse, so no statement produces that width. If a width of zero is still supplied, unknown column order abstains on `generated-write` with `unknown-relation-or-write-width`, the same as an uncounted width, and a known column order clears because that width covers no catalogued column. A counted width above zero with an unknown order still abstains on `generated-write` with `unknown-relation-or-write-width`. `INSERT ... SELECT *` covers every column, so an unknown order follows `unanalyzableSql` and a known order is a definite finding when that width covers a generated or trigger-maintained column. `INSERT ... TABLE` does not parse as a supported source, so it keeps the generic unsupported-statement diagnostic, which follows `options.unanalyzable`. A `WITH` query whose body or CTE is `INSERT`, `UPDATE`, or `MERGE` is checked as that inner statement, including `WITH RECURSIVE` and a nested `WITH`. `DELETE` is not a column write. `ON CONFLICT DO UPDATE` inside the inner statement is the assignment write. The finding is reported on the inner statement's line, so `no-mistakes-disable-next-line` immediately above that statement suppresses it.

Definite violations remain findings under every policy. The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore` keep their names.

SQL schema statements selected by `sqlInclude` also retain diagnostics when the
lenient parser cannot parse or recover them. Each diagnostic identifies the file,
statement line, and statement head, and follows the same `options.unanalyzable`
policy. Valid sibling statements remain available to the catalog. A real
`DISCARD ALL` statement does not trigger this recovery diagnostic. Existing file
and line suppressions apply; rewrite unsupported syntax into a supported static
statement or suppress the specific diagnostic with a reason.

For schema parse failures, the implicit default advises for any statement that
cannot be analyzed inside a recognized `DO`, PL/pgSQL function, or procedure body.
This includes malformed body statements: an advisory means analysis is incomplete,
not that PostgreSQL accepts the SQL. Successfully parsed body statements still
contribute facts and rule findings. At the top level, examples of complete
recognized forms that advise include:

- `REFRESH MATERIALIZED VIEW [CONCURRENTLY] view [WITH [NO] DATA]`
- `CREATE PUBLICATION name FOR ALL TABLES`
- `CREATE PUBLICATION name FOR TABLE table [, table ...]`
- `ALTER DEFAULT PRIVILEGES [FOR {ROLE | USER} role [, role ...]] [IN SCHEMA schema [, schema ...]] GRANT {ALL [PRIVILEGES] | privilege [, privilege ...]} ON {TABLES | SEQUENCES | FUNCTIONS | ROUTINES | TYPES | SCHEMAS} TO grantee [, grantee ...] [WITH GRANT OPTION]`
- `ALTER PUBLICATION name ADD TABLE table [, table ...]`
- `ALTER PUBLICATION name DROP TABLE table [, table ...]`
- Supported `REVOKE` statements.

This list is not exhaustive. Malformed or unrecognized statements retain
findings.

Privileges are `SELECT`, `INSERT`, `UPDATE`, `DELETE`, `TRUNCATE`, `REFERENCES`,
`TRIGGER`, `USAGE`, `CREATE`, `EXECUTE`, and `MAINTAIN`. `view` and each `table`
may be schema-qualified; `name`, `role`, `schema`, and `grantee` may not.
`CONCURRENTLY` precedes the view name, and `WITH` requires `DATA`. A matching
prefix with extra tokens is not recognized. Explicit rule or
repository `unanalyzable` policies override these defaults.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Use `no-mistakes-disable-next-line postgres-no-generated-column-writes` for a
known external table exception or an `unanalyzable` executor call, or the file directive for a migration utility
whose writes are validated elsewhere.

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

## Related rules

[`postgres-no-add-column`](postgres-no-add-column.md) controls schema widening;
[`postgres-sql-statement-policy`](postgres-sql-statement-policy.md) controls
which SQL statement kinds are allowed in a file.
[`postgres-column-requires-trigger`](postgres-column-requires-trigger.md) checks that a trigger-maintained column
actually has its trigger. This rule only rejects writes to the listed names.

Catalog history preserves existing definitions for `CREATE TABLE IF NOT EXISTS`
and `ADD COLUMN IF NOT EXISTS`; these statements add definitions only when absent.
When replaying `DROP COLUMN CASCADE`, the rule removes generated columns whose
recorded expressions depend on the dropped column. Positional column order stays
unknown after the drop. Legacy catalogs that omit generation expressions retain
their generated-column metadata.

Migration files replay in directory order, then by the first numeric run in each
filename (for example, `2.sql` precedes `10.sql`). Table lifecycle state keeps
schema-qualified identities. Qualified DML matches that identity; unqualified
DML matches a unique surviving table name and skips ambiguous names. Findings
include the schema when multiple live tables share a name. An unqualified CREATE
can still supply a later qualified ALTER for that same unqualified table.
Replay uses the active search path for unqualified `ALTER` and `DROP` after a
tracked path change (`SET search_path`, `SELECT set_config('search_path', ...)`,
or `RESET search_path`, including remapped `DO`/static `EXECUTE` scopes). For a
literal ordered path, replay selects the first known matching relation in that
order, checking `visible_by_bare` permanent tables alongside `pg_temp` according
to where `pg_temp` sits in the path. A visible temporary relation takes implicit
precedence before permanent schemas only when `pg_temp` is not placed later in
an explicit path. Without path evidence, replay uses an exact or unique
surviving relation. View creation (`CREATE VIEW` or catalog views) occupies the
same namespace slot so an unqualified view shadows a later permanent table, and
competing bare table/view matches or schema-less fallback ambiguities keep the
target unresolved under `unanalyzableSql`.
Migration writes use the search path active at their statement position. If it
leaves the target schema unresolved, a write that could assign a tracked
generated or trigger-maintained column on a matching table follows
`unanalyzableSql`. The same policy applies when the scoped lookup misses and
the only matching catalog entry leaves the table's schema unspecified.
Qualify the write target and supply catalog metadata for that schema.

Live table history excludes DDL inside dormant function/procedure definitions or
conditional PL/pgSQL branches. Top-level DDL and unconditional immediate DO DDL
remain visible; broad schema policy checks still inspect routine definitions.

`ALTER TABLE IF EXISTS` leaves absent tables absent. Temporary declarations may
use `GLOBAL` or `LOCAL` modifiers without changing lifecycle order. Dollar-quote
tags accept Unicode identifier characters, including `$café$` and `$東京$`.

Quoted identifier components containing dots remain distinct from qualification:
`public.orders` and `"public.orders"` have separate histories. Temporary tables
occupy the `pg_temp` namespace, shadow unqualified lookups, and leave permanent
tables intact when dropped. Exception-handler DDL is conditional and does not
change definite live table state.

Within a migration source, `ROLLBACK` restores its prior table state and
`ROLLBACK TO SAVEPOINT` discards changes after that savepoint. Committed DDL
remains part of the write catalog, including DDL executed by an immediate DO block.
`COMMIT AND CHAIN` and `ROLLBACK AND CHAIN` start a fresh tracked transaction for
subsequent statements. `ABORT AND CHAIN` has the same rollback behavior, including
optional WORK or TRANSACTION modifiers, while `AND NO CHAIN` ends the transaction.
In immediate PL/pgSQL blocks, plain `RETURN` keeps later DDL out
of definite live history. `RETURN NEXT` and `RETURN QUERY` continue execution
in set-returning routines.

`format()` statements with unresolved `%I` or `%s` relation names remain available
to broad schema policy checks, but their synthetic placeholder names do not
change live table history, even when assigned or copied through SQL variables.
`%L`, escaped `%%`, and format calls without runtime placeholders remain concrete.

`extraGeneratedColumns.table` uses PostgreSQL identifier spelling: unquoted
names fold to lowercase, and quotes preserve case or literal dots. Unqualified
entries select a temporary table first, then an exact or unique surviving
relation; ambiguous names are skipped. Qualified entries retain their selected
schema. Stale-entry checks inspect that same relation rather than a namesake.

Assignments inside conditional, loop or exception scopes invalidate static SQL
variables, so later EXECUTE statements do not replay an uncertain branch value.

The rule shares prepared PostgreSQL schema and statement facts with other enabled
checks. Its query-file `include` scope is independent of schema `sqlInclude`, and
each configured executor profile uses the shared parsed TS/JS program. Raw SQL
findings retain each inner statement's physical line, including statements inside
a multiline `DO` block, so line and next-line suppressions target that write.

## Migration ordering

SQL files that themselves define schema (`CREATE` / `ALTER` / `DROP TABLE`) are
matched statement by statement against the catalog as of that write, so an
`INSERT` that precedes a later `DROP TABLE` or ordinary recreation is still
checked against the generated definition. Other files (TypeScript, DML-only SQL)
use the final catalog. When a catalogued generated column was dropped and
re-added by `ADD COLUMN IF NOT EXISTS`, writes naming it before the drop follow
`unanalyzableSql` if its earlier generated status is unknown. Writes to other
named columns and `DEFAULT VALUES` are unaffected by that uncertainty.
DDL inside a `DO $$` body follows physical statement
order even when the body and an outer write share a line. `CREATE TABLE ... AS`,
`LIKE`, `INHERITS`, and partition tables keep an unknown positional column
order, so positional `INSERT` values are
not attributed to later `ALTER ... ADD COLUMN` generated columns.
`extraGeneratedColumns` entries also have no column order. A positional
`INSERT` into one of those tables is not attributed to a later
`ALTER ... ADD COLUMN` generated column. It follows `unanalyzableSql` and asks
for an explicit column list, because the column order is unknown. `INSERT ...
DEFAULT VALUES` names no generated column, so the finding stays clean, and its
SQL verdict abstains because the write width is uncounted. A value list of
width zero stays clean. No parsed statement produces that width. Unknown
column order still abstains on `generated-write` with
`unknown-relation-or-write-width`; a known column order clears because the
width covers no catalogued column.
`SELECT *` covers every column. `INSERT ... TABLE` keeps the generic
unsupported-statement diagnostic, which follows `unanalyzableSql`. A `WITH`
wrapper, including `WITH RECURSIVE` and a nested `WITH`, does not hide the
inner `INSERT`, `UPDATE`, or `MERGE`. `DELETE` is not a column write, and the
finding uses the inner statement's line. Quoted and unquoted column
names that differ in case are distinct during `ALTER` replay.

## Invalid UTF-8

Source text this rule reads, including standalone SQL, is decoded lossily, so a stray byte does not drop the file or replace it with an encoding failure. Other read errors contribute no source text. `unanalyzableSql` still applies to SQL the statement pass cannot parse.
