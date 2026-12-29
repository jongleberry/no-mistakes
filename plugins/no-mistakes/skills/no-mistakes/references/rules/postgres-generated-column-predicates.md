# `postgres-generated-column-predicates`

Use `schemaCatalogPath: schema.json` for one baseline or
`schemaCatalogPaths: [accounts.json, orders.json]` for separate schemas.
The rule reads each generated column’s `generatedExpression` and primary key
before replaying migrations. A generated flag alone cannot identify the source
column. Keep `extraGeneratedColumns` for definitions missing that evidence.

Keep migration filenames in execution order. A later move, rename or drop
does not suppress an earlier predicate. After `SET SCHEMA archive`, check
new findings on `archive.items.created_at` against the moved definition.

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

Ban `WHERE`, `JOIN ON`, and `ORDER BY` uses of a generated column whose
expression is a configured function of the primary key, such as
`uuid_extract_timestamp(id)`.

```yaml
rules:
  - rule: postgres-generated-column-predicates
    scope: repository
    options:
      executorNames: []
      sqlInclude: ["db/**/*.sql"]
      functions: [uuid_extract_timestamp]
      requireArgumentIsPrimaryKey: true
      clauses: [where, join, order-by]
      extraGeneratedColumns:
        - { table: events, column: created_at, sourceColumn: id }
      unanalyzableSql: ignore
```

## Why and when

A virtual generated timestamp has no btree of its own, and a stored copy needs
a second index. Filtering or sorting on `created_at` when it is
`uuid_extract_timestamp(id)` cannot use the primary-key index. Comparing or
ordering `id` against a UUIDv7 bound returns the same rows. Enable this on
application queries that read those generated columns.

## What it catches/requires

The rule reads bare column uses from statement facts and generated columns from
catalog and migration schema facts. It tracks a generated column when the expression is a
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

Every complete SQL alternative
of a branching executor call is checked, up to 16 versions. If only one path
filters or orders on a tracked generated column, that path is still reported;
all paths using the source key pass without an unanalyzable finding. Findings
keep branch-fragment source locations for suppressions. Opaque or over-cap
calls retain `unanalyzableSql` behavior.

## Options and defaults

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

`include`, `exclude`, `sqlInclude`, `importSpecifier`, `executorNames`, and
`unanalyzableSql` match `postgres-no-generated-column-writes`. `sqlInclude`
defaults to `**/*.sql`. `unanalyzableSql` defaults to `fail`.

`functions` defaults to `[uuid_extract_timestamp]`. An empty list, an empty
name, or a duplicate name is a config error. `requireArgumentIsPrimaryKey`
defaults to `true`. `clauses` defaults to `[where, join, order-by]`. An empty
list, an empty name, a duplicate, or an unknown value is a config error.
`extraGeneratedColumns` defaults to `[]`. An empty table, column, or
`sourceColumn`, or a duplicate table and column, is a config error. An entry
is stale when schema SQL or a catalog supplies enough evidence to decide
whether to track the generated column. Keep the entry if the catalog lacks
a parseable generation expression or a required primary key.

### Executor configuration

Omitting `importSpecifier`, `executorNames`, and `extraExecutorNames` is a configuration error.
Set `importSpecifier` to your database module, list `executorNames`, or set `extraExecutorNames`.
Use `executorNames: []` without a module to skip imported executor calls and retain
SQL-file/native-SQL analysis where supported.

| Option            | Default                                                      | Behavior                                                                            |
| ----------------- | ------------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| `importSpecifier` | Empty                                                        | Set to the module that originally exports the named executor.                       |
| `executorNames`   | Empty without a module; `[query, read, write]` with a module | Without a module, only explicitly listed names match named imports from any module. |
| `executorFactoryNames` | Empty | Named imports (from `importSpecifier`, a relative path that resolves into that package, or any module when it is empty) whose call result bound with `const`, `let`, `using`, or `await using` is an executor inside the declaring block. |
| `executorTypeNames` | Empty | Imported type names (`import type` or inline `type` specifiers) from `importSpecifier`, a relative path that resolves into that package, or any module when it is empty, whose annotated parameters, including optional and inline-destructured ones, are executors inside the declaring function. |
| `trustedSqlTags` | Empty | Named imports of `name` from `module`, or a subpath of `module`, are parameterized SQL tags. A renamed local binding is trusted. A default import is not. A shadowed or rebound local fails closed. The same name from another module, or a sibling prefix such as `@example/dbx`, stays untrusted. |
| `reportUnmatchedExecutorNames` | `false` | Opt in to one finding per `executorFactoryNames` / `executorTypeNames` entry that none of the files this rule scans imports from `importSpecifier`, its subpaths, or a relative path that resolves into that package, and that does not appear as a call target or type name in any scanned C# or Swift file (a typo or a wrong module silently disables checking). Reported against the config file, so line suppression does not apply; remove the entry or leave this off to silence it. Rust rule only. See Reporting unmatched names. |

`executorFactoryNames` and `executorTypeNames` add scoped executors: `tx` in
`await using tx = await openTransaction()` or `run` in `run: TxExecutor` is scanned
only inside the block or function that declares it, and a same-named identifier
elsewhere is not. Matching is by configuration only, both default to empty, and
neither counts as executor selection: still set `importSpecifier`, `executorNames`, or `extraExecutorNames`.
With a selector set, they still scan direct calls of the scoped binding. `.query` on that binding stays off unless a module or an explicit `query` name enables member queries.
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

Omitting `importSpecifier`, `executorNames`, and `extraExecutorNames` is a configuration error.
Set `executorNames: []` without `importSpecifier` to skip imported executor calls and
`.query` members, including `.query` on a factory-scoped receiver. Direct calls of an
`executorFactoryNames` or `executorTypeNames` binding are still scanned.
A configured module enables `.query` only for proven executor receivers.
Explicit `executorNames: [query]` without a module enables broad member matching.
A configured module also recognizes
its transaction helpers. Native SQL and recovered SQL-builder fragments retain
their existing scopes.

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

## Fix

Compare or sort the source primary key instead:

```sql
SELECT id FROM orders WHERE id > $1 ORDER BY id DESC LIMIT 20;
```

## Analysis

Raw SQL parse failures retain each failing statement's first code token. Separate
statements produce separate findings, and a `no-mistakes-disable-next-line`
directive immediately above one statement suppresses that failure independently.
Successfully parsed sibling statements remain analyzable.

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. At max it evaluates executor calls in TS/JS (helpers, builders, and up to 16 finite SQL alternatives per call) and SQL files selected by `sqlInclude`.

### Unanalyzable inputs

Valid PostgreSQL can still be unsupported by this analyzer. When it cannot
recover statements such as `ALTER DEFAULT PRIVILEGES`, `CREATE PUBLICATION`,
or `REFRESH MATERIALIZED VIEW`, it diagnoses them under
`options.unanalyzable`. The
same diagnostic also catches rejected syntax such as `CREATE RECURSIVE VIEW`
without its required explicit column list; it reports missing analyzer facts,
not a PostgreSQL validity verdict.

Inputs this rule cannot prove are never treated as clean; they follow `options.unanalyzable`.

- Inputs this rule cannot prove: executor calls whose SQL has no complete recovered alternative or exceeds the 16-alternative cap (for example `query(buildSql(filters))` with an unrecoverable helper), and SQL, embedded or in a `sqlInclude` file, that fails to parse. They follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. `executed SQL is not statically recoverable for generated column predicates; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore` or `SQL could not be analyzed for generated column predicates`.
  - `advise`: a non-failing advisory with the same reason.
  - `ignore`: omitted.

  Definite violations remain findings under every policy. The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore` keep their names.

SQL schema statements selected by `sqlInclude` also retain diagnostics when the
lenient parser cannot parse or recover them. Each diagnostic identifies the file,
statement line, and statement head, and follows the same `options.unanalyzable`
policy. Valid sibling statements remain available to the catalog. A real
`DISCARD ALL` statement does not trigger this recovery diagnostic. Existing file
and line suppressions apply; rewrite unsupported syntax into a supported static
statement or suppress the specific diagnostic with a reason.

`CREATE TABLE ... LIKE` statements also report an unanalyzable schema gap for
this rule because static analysis cannot prove whether copied columns include
generated columns, and they record copied-column debt when the native baseline
ratchet is enabled for `postgres-generated-column-predicates`. For example:

```sql
CREATE TABLE archived_events (LIKE events INCLUDING ALL);
```

This reports target `CREATE TABLE LIKE` with the message
``SQL statement `CREATE TABLE LIKE` could not be analyzed for postgres-generated-column-predicates (unsupported or unparseable SQL)``.
Under the implicit schema defaults it emits an advisory; explicit
`options.unanalyzable: report` fails the check and `ignore` omits it. To fix
it, declare the table's columns explicitly instead of copying them with `LIKE`,
or suppress an intentional statement with
`-- no-mistakes-disable-next-line postgres-generated-column-predicates: reason`
(or `-- no-mistakes-unanalyzable: reason` for a baseline ratchet exemption).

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

Use `-- no-mistakes-disable-next-line postgres-generated-column-predicates` in SQL
or `// no-mistakes-disable-next-line postgres-generated-column-predicates` in TypeScript.
Outside query templates, use the same syntax for `no-mistakes-disable-line` on the finding
or `no-mistakes-disable-file` at the start of the file.

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

## Related rules

`postgres-no-generated-column-writes` bans writing generated columns.
`postgres-explicit-columns` bans `SELECT *` on wide tables. This rule only
cares about predicates and sorts on generated columns.

Query `include` and `exclude` globs select query inputs; they do not discard
SQL schema inputs selected by `sqlInclude`. All supported JS/TS extensions
are included by default. The rule stays quiet when no generated columns or
`extraGeneratedColumns` entries are tracked, even if SQL is dynamic.

The live catalog applies CREATE TABLE, ALTER TABLE ADD COLUMN, DROP TABLE,
and recreation in migration-file and statement order. Qualified relation
identities remain distinct, so `public.orders` and `audit.orders` do not
share generated-column metadata. Predicates on UPDATE and DELETE are
checked alongside SELECT. Simple ORDER BY projection aliases resolve to
their projected base column. JOIN predicates use only the relations visible
at that join; CTE and derived factors prevent unqualified ownership proof.

Findings use the predicate or sort expression's actual line, including
embedded call/declaration lines, so line-specific suppressions remain
applicable. Remediation is intentionally conditional: use the source column
only with bounds or ordering that preserve the configured generation
expression's semantics and an appropriate index. Custom functions and
non-primary-key source columns do not imply UUIDv7 or primary-key indexing.
Extra entries identify their configured source column without guessing which
function generated it.

The Rust statement facts expose `mutation_column_uses`; each column use
includes `candidate_tables` for its expression scope. Schema facts expose
ordered `SqlTableSchemaEvent` entries through `table_events`; existing
unqualified schema metadata retains its prior meaning. Aggregate and
standalone checks borrow these projections from one request fact pass.

## Invalid UTF-8

Source text this rule reads, including standalone SQL, is decoded lossily, so a stray byte does not drop the file or replace it with an encoding failure. Other read errors contribute no source text. `unanalyzableSql` still applies to SQL the statement pass cannot parse.

## Compare a local check with a live catalog

The repository fixture `fixtures/postgres-generated-live` scans only
`db/**/*.sql`. Its configuration tracks `abs` and names no catalog path.
The separate `schema.sql` defines `magnitude` as `abs(id)` on both
`readings` and `samples`, each with primary key `id`.

Set `EXAMPLE_DB` to an unused local database name. From the repository root,
load the schema into a fresh database.

```sh
createdb "$EXAMPLE_DB"
export CATALOG_DB="postgresql:///$EXAMPLE_DB"
psql -X -v ON_ERROR_STOP=1 "$CATALOG_DB" -f fixtures/postgres-generated-live/schema.sql
```

### Before adding `--connection-env` (exit 0)

```sh
no-mistakes check --root fixtures/postgres-generated-live --format yml
```

```text
advisories: []
codebase: []
integration: []
queues: []
react: []
rules: []
warnings: []
```

### After adding `--connection-env` (exit 1)

```sh
no-mistakes check --root fixtures/postgres-generated-live --format yml --connection-env CATALOG_DB
```

```text
advisories: []
codebase: []
integration: []
queues: []
react: []
rules:
- file: .no-mistakes.yml
  import: public.samples.magnitude
  line: 9
  message: 'stale postgres-generated-column-predicates extraGeneratedColumns entry: public.samples.magnitude; the catalog already lists the column as generated, so remove the entry'
  rule: postgres-generated-column-predicates
  target: magnitude
- file: db/filter.sql
  line: 1
  message: 'db/filter.sql:1: WHERE filters public.readings.magnitude, which is generated from abs(id); consider using id directly with a bound or ordering that preserves the generation expression''s semantics and uses an appropriate index'
  rule: postgres-generated-column-predicates
  target: magnitude
skills:
- name: postgresql-rules
  rules:
  - postgres-generated-column-predicates
warnings: []
```

The live catalog identifies `readings.magnitude` in `WHERE magnitude > 10`
and makes the manual entry for `public.samples.magnitude` redundant.
Remove that entry when using this catalog. To preserve the predicate for
negative IDs, use `id < -10 OR id > 10`. The separate query in
`db/source.sql` selects `magnitude` but filters on `id`, so it passes both
checks. Drop the example database with `dropdb "$EXAMPLE_DB"`.
