# `postgres-sql-statement-policy`

The rule checks SQL files selected by `sqlInclude`. For JavaScript and
TypeScript, configure executors or enable `reportRawSqlLiterals`. At
maximum effort the rule also checks Rust calls through configured SQLx
executors.

For Rust SQLx, see [executor configuration](../docs/configuration/rules.md#rust-sqlx-executors).

## Setup

For other statement policies, configure `postgres-sql-statement-policy` with
`bannedStatements`, `bannedSettings`, or `bannedClauses`. Use
`bannedClauses: [create-extension-version, drop-cascade]` to ban version pins
and cascading drops. `sqlInclude` selects raw SQL files.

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

Flags configured PostgreSQL statement kinds, settings, and clauses in matching
SQL files and configured JavaScript/TypeScript executor calls. Use this to keep tests,
helpers, or seed files from changing shared database state or bypassing
constraints, or to stop migrations from adding explicit transaction-control
statements when the migration runner already owns the transaction. The rule
recognizes 37 statement kinds: 29 DDL/truncate kinds (`CREATE TABLE`,
`ALTER TABLE`, `CREATE INDEX`, `CREATE VIEW`, `TRUNCATE`, `DROP INDEX`,
`DROP VIEW`, `CREATE DATABASE`, `DROP DATABASE`, `ALTER DATABASE`,
`ALTER SYSTEM`, `CREATE SCHEMA`, `ALTER SCHEMA`, `DROP SCHEMA`,
`CREATE TRIGGER`, `DROP TRIGGER`, `CREATE FUNCTION`, `CREATE PROCEDURE`,
`DROP FUNCTION`, `DROP PROCEDURE`, `DROP TABLE`, `CREATE TYPE`, `DROP TYPE`,
`ALTER VIEW`, `ALTER TRIGGER`, `ALTER FUNCTION`, `ALTER PROCEDURE`,
`ALTER INDEX`, and `ALTER TYPE`) and 8 transaction-control kinds (`BEGIN`,
`START TRANSACTION`, `COMMIT`, `END`, `ROLLBACK`, `SAVEPOINT`,
`RELEASE SAVEPOINT`, and `ROLLBACK TO SAVEPOINT`). `CREATE UNIQUE INDEX` counts as `CREATE INDEX`; materialized views
count as `CREATE VIEW` / `DROP VIEW`; and `CREATE TEMP TABLE` counts as
`CREATE TABLE`. `ALTER TABLE` also covers `ENABLE` and `DISABLE TRIGGER`.
`CREATE OR REPLACE FUNCTION` and `CREATE OR REPLACE PROCEDURE` map to their
respective `CREATE` kinds. PL/pgSQL `BEGIN` and `END` block delimiters inside
`DO`, function, and procedure bodies are not reported as transaction-control
statements, while explicit `COMMIT` or `ROLLBACK` statements inside routine
bodies are still reported.

The rule uses shared schema facts (`extract_migration_facts`,
`collect_postgres_facts`) including direct statements peeled out of executable
PL/pgSQL `DO`, function, and procedure bodies and statically recoverable
`EXECUTE` strings, qualified or unqualified `format()` templates, and assigned
string variables. Routine bodies may be dollar, plain, escaped, Unicode (with
custom `UESCAPE`), or newline-concatenated strings.
Ordinary strings, comments, non-PL/pgSQL functions, and runtime-built
expressions remain inert. It does not re-parse SQL with a private parser.

The rule checks every complete
SQL alternative of a branching
executor call, up to 16 versions. Choosing between `SELECT` and a banned
`TRUNCATE`, or appending a banned setting on only one path, still reports that
path. All allowed versions pass without an unanalyzable finding. Findings map
to the physical branch fragments for suppressions; opaque or over-cap calls
retain `unanalyzableSql` behavior.

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    options:
      sqlInclude: ["db/config-driven/**/*.sql"]
      bannedStatements:
        - CREATE TABLE
        - ALTER TABLE
        - CREATE INDEX
        - CREATE VIEW
        - TRUNCATE
        - DROP INDEX
        - DROP VIEW
```

`sqlInclude` defaults to `**/*.sql`. Omitting `bannedStatements` selects the
seven default kinds above; setting `bannedStatements: []` explicitly disables
statement-kind findings. Settings and clauses can still be checked independently.
For example, this policy flags `statement_timeout` changes but permits every
statement kind:

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    options:
      importSpecifier: '@scope/psql'
      bannedStatements: []
      bannedSettings: [statement_timeout]
      unanalyzableSql: ignore
```

`bannedSettings` is independent: it continues to apply when statement kinds
are disabled, and `bannedSettings: []` disables setting checks. Embedded SQL
is opt-in through `importSpecifier` or explicit `executorNames`. With
`importSpecifier`, executor names default to `query`,
`read`, and `write`. `executorFactoryNames` enables local handles returned by
configured named factory imports, and `executorTypeNames` enables parameters
annotated with configured imported executor types. For `.query`, the receiver
can also be a nested parameter property declared by an interface, type alias,
or inline object. Follow `unprovenMemberQuerySites[].reason` to the missing
type or property. Declare an explicit executor property instead of relying on
an index signature, `any`, `unknown`, a generic, or a mixed union. `null`,
`undefined` and `void` do not make a union mixed: `client: PoolClient | null` is
proven the same way as `client: PoolClient`. The proof
follows re-exports, `export *` and tsconfig `paths` aliases, type aliases and
intersections (a property on any member counts; an `any` member abstains), and
a workspace package's declared `types`/`exports` entry, such as `dist/*.d.mts`.
For `input.query(sql)` with `input: { query: QueryExecutor }`, declare a call
signature on the configured executor type. For an arrow callback, declare
its parameter type in the helper signature. For a transaction handle, declare
the return type of the function that produces it, including the async disposal
method `await using` needs. The function may be a factory result bound in the
file or a value imported directly from the configured executor module:

```ts
// @scope/psql declares:
export interface Transaction {
  client: Client
  [Symbol.asyncDispose](): Promise<void>
}
export declare function makeBegin(options: object): () => Promise<Transaction>
export declare function begin(): Promise<Transaction>

// caller.ts
import { begin as beginDirect, makeBegin } from '@scope/psql'
const begin = makeBegin({})
await using tx = await begin()
await tx.client.query(sql) // proven: Client is in executorTypeNames
await using direct = await beginDirect()
await direct.client.query(sql) // proven the same way
```

The proof reads the type of the function that produced the handle: the
`makeBegin(...)` call for a factory result, or the imported value's declaration
when that value comes from the configured executor module. A same-shaped
`begin` imported from another module is not followed; its query stays in
`unprovenMemberQuerySites`. A declared `Promise<any>` return also abstains.

An inline `(await pool.connect()).query(sql)` or a `const client = await pool.connect()` takes the declared return type of
`connect` on the type of `pool`, read from the package's declaration (for
example `@types/pg`). For overloads, every possible return must prove the
executor. A required function parameter excludes that overload from a
zero-argument call. Optional callbacks and spread arguments keep ambiguous
signatures in play. Give every matching overload a concrete executor return
or expose the executor through an explicitly typed binding.
Keep the declaration files for re-exported types available. The reader can
follow a named re-export to its defining dependency and an explicit ambient
namespace alias to the imported type. A same-named sibling does not count.
Built-in `Disposable` and `AsyncDisposable` parents or intersection members do
not invalidate a proven method unless locally shadowed.
The reader abstains on an undeclared method, an
unawaited promise, a generic method, and a name bound more than once in the
file. A type named in `executorTypeNames` that a first-party workspace
package's declaration file declares is that executor; a barrel that only
re-exports it declares nothing. `trustedSqlTags` accepts
`{ module, name }` entries, as in `postgres-sql-shape-policy`.

When supplied, `bannedStatements` accepts any recognized statement kind, the
case-insensitive `ddl` group (which expands to all 29 DDL/truncate kinds), or
the case-insensitive `transaction-control` group (which expands to all 8
transaction-control kinds). An explicit empty list disables all statement-kind
checks. Kind names ignore case and repeated whitespace. An unknown kind or
group is a configuration error.

`include` and `exclude` may be set on the rule entry or under `options`.
Both placements narrow SQL files and JavaScript/TypeScript executor sources.
When both are present, the scopes intersect: a file must pass both include
filters and neither exclude filter. Empty include lists leave that layer
unrestricted. `sqlInclude` additionally selects only SQL files.

For example, these nested globs select backend sources while excluding tests:

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    options:
      importSpecifier: '@example/db'
      include: ['backend/**']
      exclude: ['**/__tests__/**']
      bannedSettings: [statement_timeout]
      unanalyzableSql: ignore
```

`unanalyzableSql` defaults to `fail`; `ignore` skips unanalyzable calls, and
`fail` reports dynamic executor arguments without complete alternatives and
unparseable recovered SQL. No executor module or factory is inferred from
project conventions.

`bannedSettings` is an optional list of PostgreSQL configuration parameter
names and defaults to empty. Names match case-insensitively in `SET`, `SET
LOCAL`, `SET SESSION`, `set_config('name', ...)`, and `ALTER DATABASE` or
`ALTER SYSTEM ... SET` statements. `set_config` must be unqualified or called
through `pg_catalog`, and its first argument must be a static string literal.
`SET TIME ZONE` (including `LOCAL` or `SESSION`) matches the parameter `timezone`.
Settings findings use target `setting:<name>`. Dynamic setting names are not
matched. Statement kinds and settings found in recoverable routine bodies or
static `EXECUTE` strings are checked like top-level SQL. Statement bans also
check SQL-standard `BEGIN ATOMIC` routine bodies. Nested statements report on
their own lines, including repeated `COMMIT` or `ROLLBACK` in a dollar-quoted
`DO` block. If parsing fails,
recognized kinds and settings are still checked; `unanalyzableSql` controls any
remaining unanalyzable SQL.

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    include: ['**/*.test.ts', 'test-helpers/**']
    options:
      importSpecifier: '@example/db'
      trustedSqlTags: [{module: '@example/db', name: sql}]
      executorFactoryNames: [beginTransaction]
      executorTypeNames: [TransactionQuery]
      bannedStatements: [ddl]
      bannedSettings: [session_replication_role]
      unanalyzableSql: fail
```

For example, this test helper takes schema locks that can stall parallel tests:

```ts
import { query, sql } from '@example/db';
await query(sql`ALTER TABLE orders ADD CONSTRAINT reject_writes CHECK (false)`);
```

Inject failures through an executor seam instead:

```ts
const failingQuery: TransactionQuery = async statement => {
  if (statement.text.startsWith('UPDATE orders')) throw new Error('injected');
  return query(statement);
};
```

The same rule options work through the asynchronous Node `check()` API.

Counterexample: schema DDL in a config-driven file.

```sql
CREATE TABLE foo (id uuid PRIMARY KEY);
SET LOCAL session_replication_role = replica;
```

Fix: keep schema DDL in migrations, and inject failures through an executor
seam instead of changing shared schema or database settings.

```sql
INSERT INTO foo (id) VALUES ('00000000-0000-0000-0000-000000000001')
  ON CONFLICT (id) DO NOTHING;
```

Outside query templates, use `no-mistakes-disable-next-line postgres-sql-statement-policy` or
`no-mistakes-disable-line` for a one-off, or `no-mistakes-disable-file`
when a whole file is an intentional exception.

## SQL built from imported constants

When the module running the query imports a string list, another importer
can use `for (const name of tables)`. When the exporting module queries its
own list, that same loop in any importer keeps the list open.
A `for...of` over objects exposes the original rows, and `for await...of`
keeps either kind of list open. See the [accepted importer reads](postgres-bounded-statements.md).

Executed SQL stays readable when its parts come from another module, by name,
alias or one named re-export:

- `list.map((item) => `…${item}…`).join(sep)` directly in the template, over an
  exported `as const` string tuple. The callback may only paste its one item.
  You can also store the mapped array in a local `const`, for example
  `` const parts = list.map(item => `t.${item}`) ``, then interpolate
  `parts.join(", ")`. Any other reference to the array before the join ends
  the proof, as does a change from a closure or loop.
- `const target = catalog[key]` then `${target.table}`, over an exported
  `{ key: { … } } as const` catalog, with a parameter typed
  `key: keyof typeof catalog`. Fields of one row stay paired.
- `flag ? `…${name}…` : `…`` where `name` has a type made from an imported
  `as const` tuple. Both arms must be templates and the test a plain flag or
  its negation.
- A builder that returns `{ text, values }` with a constant `.map().join()`,
  as the whole `text` or part of it. The joined list must be declared in the
  builder's own module.
- A helper that returns joined text, such as
  `` (alias) => NAMES.map(name => `${alias}.${name}`).join(', ') ``. It may join
  a closed list of its own module, an array literal, or a list it is given. The
  separator and every element must be known strings, and a function called in the
  callback may only format its arguments. A list that the module changes or
  exports, also with `as const`, or an unknown one from the caller leaves the
  statement unanalyzable.

- `const enabled = tables.filter(row => row.enabled)` then a guarded `.find`,
  over an exported list, including one built with `map` from an `as const`
  object. Fields may be tested and negated; the filtered list must be a `const`
  that is only read.
- A top-level `const targets = [CAT, DOG] as const` of exported object literals,
  or of `{ table: CAT.table }` rows, read through a guarded `.find`. Only paste
  or compare the found row's fields.

For those runtime forms, the statement stays unanalyzable when the value is
`let`, written by any module, spread or computed, has no `as const` (for
string lists and catalogs), is missing, sits behind a cycle or `export *`, or
is used in a form not listed here.
One write to any export of a module keeps all of that module's lists and catalogs
unproven, so move a list that code writes into its own module.

`check` follows named re-exports of string lists, object lists and catalogs.
This includes both `export { bins } from './bins'` and a named import followed
by `export { bins }`. `export *` still counts as a write.

When SQL analysis needs the runtime contents of an imported list or catalog,
it checks how each importer uses that value. Examples include
`.filter`, `.map().join()` over an imported tuple, `for...of` over an imported
list, a guarded `.find`, guarded `NAME[position]` with a `number` position,
and `catalog[key]`.

A `(typeof NAME)[number]` annotation expands statically without that scan,
even if the querying module also reads `NAME.length` and another importer
uses `for await...of` or `join`.

## SQL built from a closed set of values

These are read whether the list is declared here or imported:

- `const row = tuple[position]` with a `position: number` parameter, followed by
  `if (!row) return`/`throw`, or used inside `if (row) …`.
- A same-file helper that returns SQL, called with a `const` ternary of strings
  or a parameter typed as a string union, through an alias or not. When the
  call would pass 16 alternatives, only `const` ternaries and sets read from a
  type declared elsewhere can be left unexpanded, those with the most values
  first: the statement is read if the helper never pastes them, and is
  unanalyzable if it does. A union written inline on the parameter
  (`table: 'cats' | 'dogs'`) and a typed member of an object-typed parameter are
  always expanded. Narrow the type to fix either.
- A local list filtered by a parameter typed as one of its members, then
  `selected.map(paste).join(sep)`, where `paste` is `(item) => `…${item}…``.
  Declare the parameter's type: with a plain `string` the filter may keep
  nothing, and the statement stays unanalyzable when that is not valid SQL.
  The filtered list may only be mapped and joined.

## Clause policy example

A development database may already have an extension version that a fresh
server image no longer ships. A cascading drop can also remove dependent
objects that the migration never names. Ban both clauses in migrations while
allowing the underlying statement kinds.

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    options:
      sqlInclude: ['db/migrations/**/*.sql']
      bannedStatements: []
      bannedClauses: [create-extension-version, drop-cascade]
```

Both statements below are findings with this configuration.

```sql
CREATE EXTENSION IF NOT EXISTS widgets VERSION '1.4';
DROP VIEW widget_summary CASCADE;
```

The explicit empty `bannedStatements` list makes this a clause-only policy.
Omitting that option also enables the seven default statement-kind bans.

Omit `VERSION` to use the server's default extension version. Drop dependent
objects explicitly in dependency order, then use `RESTRICT` on the original
drop so unexpected dependencies stop the migration.

```sql
CREATE EXTENSION IF NOT EXISTS widgets;
DROP VIEW widget_dashboard RESTRICT;
DROP VIEW widget_summary RESTRICT;
```

For an intentional exception, use a next-line directive above the statement,
a line directive on the statement's first line, or a file directive for a
dedicated exception file.

```sql
-- no-mistakes-disable-next-line postgres-sql-statement-policy
CREATE EXTENSION IF NOT EXISTS widgets VERSION '1.4';
```

```sql
DROP VIEW widget_summary CASCADE; -- no-mistakes-disable-line postgres-sql-statement-policy
```

```sql
-- no-mistakes-disable-file postgres-sql-statement-policy
DROP VIEW widget_summary CASCADE;
```

## Transaction-control policy example

When a migration runner already wraps each migration file in a transaction,
adding `BEGIN`, `COMMIT`, `ROLLBACK`, or savepoints inside a migration breaks
transactional guarantees or conflicts with the runner. Scope the ban to
migration files so standalone scripts outside that glob remain unaffected.

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    options:
      sqlInclude: ['migrations/**/*.sql']
      bannedStatements: [transaction-control]
```

Counterexample: explicit transaction control in a runner-managed migration.

```sql
-- migrations/001_create_widgets.sql
BEGIN;
CREATE TABLE widgets (id uuid PRIMARY KEY);
COMMIT;
```

Fix: remove explicit transaction-control statements so the migration runner
owns the transaction.

```sql
-- migrations/001_create_widgets.sql
CREATE TABLE widgets (id uuid PRIMARY KEY);
```

For an intentional exception (such as a migration configured to run outside a
transaction), suppress the statement or file:

```sql
-- no-mistakes-disable-next-line postgres-sql-statement-policy
BEGIN;
```

```sql
COMMIT; -- no-mistakes-disable-line postgres-sql-statement-policy
```

```sql
-- no-mistakes-disable-file postgres-sql-statement-policy
BEGIN;
COMMIT;
```

## Single-statement transactions

Use a separate advisory application for standalone scripts so the transaction
hint has its own severity.

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    severity: advisory
    options:
      sqlInclude: ['db/jobs/**/*.sql']
      bannedStatements: []
      singleStatementTransactions: true
```

The option defaults to `false`. The advisory points to the opening
`BEGIN` or `START TRANSACTION` when one parsed query, insert, update, or
delete is followed by a plain `COMMIT` or `END`. It requires default
transaction settings and enough parsed or recovered statements to establish
the transaction boundaries. A completely recovered utility inside a transaction
counts as work in that transaction. A later transaction with one parsed write
can still receive the advisory. Transaction options, savepoints, chained
commits, and rollbacks can change semantics.

```sql
BEGIN;
UPDATE jobs SET claimed = true WHERE id = 42;
COMMIT;
```

PostgreSQL already executes an individual statement atomically. Run the
update on its own to avoid extra transaction commands when the wrapper has
no separate purpose. Use the ordinary rule suppression directive on the
opening statement for intentional exceptions.

## Raw SQL literals in JS/TS files

Set `reportRawSqlLiterals: true` to ban raw SQL literals in included
JavaScript and TypeScript files even when the text never reaches a configured
executor (for example, constants, object properties, return values, or
arguments to local helpers). The option defaults to `false`.

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    include: ['**/*.test.ts']
    options:
      bannedStatements: []
      reportRawSqlLiterals: true
      rawSqlExemptCalls:
        - name: expect
        - module: '@example/sql-parser'
          name: parseSql
```

When enabled, the rule inspects every runtime string literal (including quoted
JSX attribute values such as `<Runner query="SELECT id FROM users" />`),
template literal, tagged template, and `+` concatenation containing at least
one string or template literal in included JS/TS/TSX files (excluding
TypeScript type annotations, non-computed property keys, module specifiers, and
JSX text children, which are treated as prose) using the project's PostgreSQL
parser. Template interpolations (`${...}`) and non-literal `+` operands stand
for one unknown value or identifier inside a statement. Leading interpolations
and dynamic operands can supply comments, so a complete statement after them
still counts, as in `` query(`${prefix} SELECT 1`) ``. Text that does not parse as one or more
PostgreSQL statements stays quiet without an `unanalyzable` diagnostic (for a
non-parsing `+` chain with dynamic operands, each operand is still checked so
SQL literals inside calls such as `'x' + run('SELECT 1')` or standalone SQL
operands are still reported).

Only PostgreSQL statement variants are allowed. These stay quiet:

- Non-PostgreSQL `sqlparser` variants (`USE`, `PRINT`, `RETURN`, `OPEN`,
  `ASSERT`, `RAISE`, `PRAGMA`, MySQL `EXPLAIN table`, DuckDB `LOAD`, Snowflake
  `SET (a, b) = (...)`, etc.), so labels such as `'Use template'` and `'Return
  home'` stay quiet.
- From-less `SELECT` projecting only bare identifiers or `*`, and
  parentheseless `CALL`.
- Single bare words without `;` or SQL comments (`'end'`, `'begin'`,
  `'commit'`), except for uppercase `BEGIN`, `COMMIT`, `ROLLBACK`, `VACUUM`, and
  `ANALYZE`.
- `SHOW` and `RESET` whose parameter is not a plausible PostgreSQL setting: a
  name with `_` or `.`, `ALL`, a one-word setting (`autovacuum`, `bonjour`,
  `datestyle`, `fsync`, `geqo`, `intervalstyle`, `jit`, `port`, `role`,
  `seed`, `ssl`, `timezone`, `xmlbinary`, `xmloption`), `SHOW TIME ZONE`,
  `SHOW TRANSACTION ISOLATION LEVEL`, or `RESET SESSION AUTHORIZATION`.

### Words or SQL

A statement made only of bare words and numbers is prose unless it shows a sign
of SQL. Any one of these is a sign:

- an all-uppercase keyword of two or more letters;
- `;` or an SQL comment;
- an operator, comma, parenthesis, `*`, or `$1`. A hyphen or slash inside a
  word (`e-mail`, `date/time`) is not an operator, and parentheses and `&` do
  not count in a `Select ...` label with a capitalized first word and no `FROM`;
- a quoted value or identifier;
- `.` or `_` in a name;
- a command phrase written with a lowercase first word, such as `select ...
  from`, `delete from`, `insert into`, `drop table`, `grant ... to`, `begin
  transaction`, or `show all`.

A template hole or dynamic operand counts as one unknown word, not as a sign.

So `'Select all'`, `'Select all (12)'`, `'Select 3 items'`, `'Show all'`,
`'Set status to active'`, and `'Create database backup'` stay quiet, while
`'select id from users'`, `'delete from users'`, `'SELECT ALL'`, and
`'Select * from users'` are reported.

Known limits, where one string can be either:

- Real SQL made only of words with a capitalized first word stays quiet
  (`'Select id from users'`, `'Delete from users'`), and so does a from-less
  `'Select now()'`. Write the keywords in one case to have it reported.
- A lowercase label that reads as a command is reported (`'delete from cart'`,
  `'show all'`, `'grant access to admin'`, `'drop table users'`).
- Lowercase SQL with no command phrase stays quiet (`'truncate users'`,
  `'close cur'`, `'deallocate all'`, `'set mode to dark'`).

Each matching literal is reported once at its outermost expression with target
`raw-sql-literal`. When executor checks also run and already report a finding
whose byte offset falls inside that literal's span, the literal is not reported
a second time. Included JS/TS files that fail to read or parse are reported in
`incomplete` rather than skipped silently.

`rawSqlExemptCalls` lists imported or global calls whose direct arguments (and
fluent matcher chains rooted at an exempt call, such as
`expect(captured).toContain(...)` or `expect(captured).not.toContain(...)`) are
exempt:

- With `module` set: matches named, aliased, default (`name: default` or
  `name: default.equal`), namespace (`import * as ns; ns.parseSql(...)`), and
  top-level CommonJS `require` imports from `module` or its subpaths.
- With `module` omitted: matches an unshadowed global call path (including
  `globalThis.<name>`). Shadowed local bindings or imports do not match.
- Non-exempt calls and template tags other than `String.raw`, `new`
  expressions, functions, and classes nested inside an exempt call reset
  exemption, so `expect(await helper('SELECT 1')).toBe(1)` and
  ``expect(sql`SELECT 1`)`` still report `SELECT 1`.

Use the ordinary rule directives (`no-mistakes-disable-next-line`,
`no-mistakes-disable-line`, `no-mistakes-disable-file`) for intentional
exceptions.

## Why and when

Statement kinds come from SQL statements, not comment banners or identifiers
containing words such as `table`. Findings point to their own statement.

Use this rule on seed, config, or runtime SQL directories where schema DDL must
remain in migrations and the file's allowed purpose should be machine-checked.

## What it catches/requires

The rule reports each configured banned statement kind, setting, and clause in
included SQL and configured executor calls. This includes statically recoverable
statements inside supported PL/pgSQL bodies and static `EXECUTE` strings.

The first statement after `<<label>> BEGIN` is checked too. For example,
ban `CREATE SCHEMA` with `bannedStatements` and `create-extension-version`
with `bannedClauses` to reject schema creation and pinned extension versions
while allowing `CREATE EXTENSION pg_trgm`.

## Options and defaults

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

`sqlInclude` defaults to `**/*.sql`. `bannedStatements` defaults to `CREATE
TABLE`, `ALTER TABLE`, `CREATE INDEX`, `CREATE VIEW`, `TRUNCATE`, `DROP INDEX`,
and `DROP VIEW`; `CREATE UNIQUE INDEX` and materialized views map to those
categories.
`ddl` expands to all 29 DDL/truncate kinds; `transaction-control` expands to
all 8 transaction-control kinds (`BEGIN`, `START TRANSACTION`, `COMMIT`, `END`,
`ROLLBACK`, `SAVEPOINT`, `RELEASE SAVEPOINT`, and `ROLLBACK TO SAVEPOINT`).
`bannedStatements: []` disables statement-kind checks; `bannedSettings` defaults to `[]`
and matches literal setting names in `SET`, `SET LOCAL`, `SET SESSION`,
supported `set_config()` calls, and database/system `SET` statements. Kind and
group names are case-insensitive and ignore repeated whitespace; unknown kinds
and groups are configuration errors.

`bannedClauses` defaults to `[]` and applies independently of
`bannedStatements` and `bannedSettings`. Use these exact names. An unknown
name is a configuration error.

| Clause name | SQL matched |
| --- | --- |
| `create-extension-version` | An explicit `VERSION` option in `CREATE EXTENSION`. |
| `drop-cascade` | `CASCADE` on `DROP VIEW`, `DROP MATERIALIZED VIEW`, `DROP TABLE`, `DROP FUNCTION`, `DROP TYPE`, `DROP SCHEMA`, `DROP INDEX`, `DROP EXTENSION`, `DROP SEQUENCE`, single-name `DROP DOMAIN`, `DROP TRIGGER ... ON ...`, `ALTER TABLE ... DROP [COLUMN] ...`, `ALTER TABLE ... DROP CONSTRAINT ...`, and `TRUNCATE`. |

Clause coverage excludes `ALTER EXTENSION ... UPDATE TO`, `DROP OWNED ... CASCADE`,
and multi-name `DROP DOMAIN ... CASCADE`. `CREATE EXTENSION ... CASCADE` installs
required extensions and falls outside the cascading-drop policy. See
PostgreSQL's `CREATE EXTENSION` documentation.

The rule reports a matched clause once per statement at the statement's start
with target `clause:<name>`. It checks SQL files selected by `sqlInclude` and
each complete SQL alternative at configured executor calls. The clause checks
use parsed extension options and cascading operations. Unsupported SQL
syntax follows the existing `unanalyzableSql` policy.

## Valid example

```sql
-- db/config-driven/seed.sql
INSERT INTO foo (id) VALUES ('00000000-0000-0000-0000-000000000001')
  ON CONFLICT (id) DO NOTHING;
```

## Counterexample

```sql
-- db/config-driven/seed.sql
CREATE TABLE foo (id uuid PRIMARY KEY);
SELECT pg_catalog.set_config('session_replication_role', 'replica', true);
```

## Fix

Move schema DDL to a migration directory, or narrow `sqlInclude` and the banned
set to match the file's intentional role.

## Analysis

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
  - `report` (default): fails as a finding, e.g. `executed SQL is not statically recoverable for statement policy; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore`. Executed SQL that was read but does not parse gets `executed SQL could not be parsed for statement policy; rewrite it as parseable SQL, or set unanalyzableSql: ignore`.
  - `advise`: a non-failing advisory explaining what could not be read and how to fix it (using the rule's own sentences for unrecoverable or unparseable SQL). Raw residual reason codes remain in `sqlVerdicts[].residualReasons` when `--include-sql-verdicts` is passed. Schema-file diagnostics keep one message at either severity.
  - `ignore`: omitted.

  Definite violations remain findings under every policy. The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore` keep their names.

Raw SQL parse failures are reported on the line of each failing statement's first
code token. Separate statements produce separate findings, and a
`no-mistakes-disable-next-line`
directive immediately above one statement suppresses that failure independently.
Successfully parsed sibling statements remain analyzable. Unsupported syntax,
including expressions with `COLLATE`, still follows `options.unanalyzable`; this
location behavior does not make that syntax parse successfully. A real `DISCARD
ALL` statement does not trigger a recovery diagnostic. Rewrite unsupported syntax
into a supported static statement or suppress the specific diagnostic with a
reason.

For schema parse failures, the implicit default advises for any statement that
cannot be analyzed inside a recognized `DO`, PL/pgSQL function, or procedure body.
This includes malformed body statements: an advisory means analysis is incomplete,
not that PostgreSQL accepts the SQL. Successfully parsed body statements still
contribute facts and rule findings. At the top level, examples of complete
recognized forms that advise include the list below. The list is not exhaustive:
`CREATE PUBLICATION name` without `FOR`, `ALTER PUBLICATION` add, drop, rename,
owner, and set forms, `DROP PUBLICATION`, and supported `REVOKE` also advise.
Malformed and unrecognized statements retain findings.

- `CREATE USER name [WITH]` with boolean login, inheritance, role/database
  creation, superuser, replication, or row-security bypass flags. Other user
  options still require separate parser support.
- `REFRESH MATERIALIZED VIEW [CONCURRENTLY] view [WITH [NO] DATA]`
- `CREATE PUBLICATION name FOR ALL TABLES`
- `CREATE PUBLICATION name FOR TABLE table [, table ...]`
- `ALTER DEFAULT PRIVILEGES [FOR {ROLE | USER} role [, role ...]] [IN SCHEMA schema [, schema ...]] GRANT {ALL [PRIVILEGES] | privilege [, privilege ...]} ON {TABLES | SEQUENCES | FUNCTIONS | ROUTINES | TYPES | SCHEMAS} TO grantee [, grantee ...] [WITH GRANT OPTION]`

Keep valid top-level `CREATE EXTENSION` statements in place when fixing an
unreadable neighbor. The parser also accepts `ALTER COLUMN` settings for
statistics, storage and column options, plus qualified names such as
`GROUP BY rollup.id` or `GROUP BY cube.id`. The column settings still count
as `ALTER TABLE` under the default ban.

Privileges are `SELECT`, `INSERT`, `UPDATE`, `DELETE`, `TRUNCATE`, `REFERENCES`,
`TRIGGER`, `USAGE`, `CREATE`, `EXECUTE`, and `MAINTAIN`. `view` and each `table`
may be schema-qualified; `name`, `role`, `schema`, and `grantee` may not.
`CONCURRENTLY` precedes the view name, and `WITH` requires `DATA`. A matching
prefix with extra tokens is not recognized. Explicit rule or
repository `unanalyzable` policies override these defaults.

`CREATE SCHEMA` is recovered inside `DO` and PL/pgSQL bodies just as at the top
level. Integer `FOR` ranges accept compact `..` delimiters and expression bounds,
including `1..array_length(parts, 1) - 1`. Malformed bounds remain unanalyzable;
diagnostic heads retain the original punctuation rather than spelling `..` as
separate dots. Recognized forms do not exempt actual table, constraint, or
statement-policy violations.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Use `no-mistakes-disable-next-line postgres-sql-statement-policy` or
`no-mistakes-disable-line postgres-sql-statement-policy` for an approved
statement exception. Use `no-mistakes-disable-file postgres-sql-statement-policy`
for an approved file exception.

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

## Related rules

[`postgres-no-add-column`](postgres-no-add-column.md) governs migration column
shape; [`postgres-constraint-validate`](postgres-constraint-validate.md)
checks phased constraint rollout.

With `unanalyzableSql: advise`, opaque or parse-failed SQL produces one residual
advisory per executor call and configured application, including all unresolved
statement kinds/settings. The advisory uses the executor call line, and its
`target` lists sorted unresolved checks. Proven violations retain their SQL
origin lines. The optional SQL verdict ledger still records every obligation.

## Invalid UTF-8

Source text this rule reads, including standalone SQL, is decoded lossily, so a stray byte does not drop the file or replace it with an encoding failure. Other read errors contribute no source text. `unanalyzableSql` still applies to SQL the statement pass cannot parse.

## Plan scenario evidence

Use `planEvidence` to require a checked-in JSON plan for selected query
shapes in standalone SQL files. This check is opt-in.

```yaml
rules:
  - rule: postgres-sql-statement-policy
    scope: repository
    options:
      sqlInclude: ['db/queries/**/*.sql']
      bannedStatements: []
      planEvidence:
        directory: db/plans
        shapes: [materialized, lateral, union, distinct, recursive-cte]
```

The line directly above each matching statement must contain a
`-- plan-scenario: <id>` comment. The identifier may contain ASCII letters,
digits, hyphens, or underscores. The file `<id>.json` must exist in the
configured repository-relative directory and parse as JSON. Use a saved
plan for the query and scenario under review. This check validates the
reference and artifact syntax.

```sql
-- plan-scenario: pending-jobs-by-owner
WITH candidates AS MATERIALIZED (SELECT id FROM jobs WHERE owner_id = $1 LIMIT 50)
SELECT id FROM candidates;
```

With the configuration above, the example requires
`db/plans/pending-jobs-by-owner.json`. Add the actual scenario plan or simplify
the query. For an intentional exception, use file suppression or place the
next-line suppression on the statement with the reason on the directive.

### Embedded executor scenarios

Add a nonempty `embeddedScenarios` list to opt in for TS/JS. Omit it to
keep the standalone check alone. For example, these rule options cover
`run("select distinct id from jobs")` imported from `@example/db`.

```yaml
# Partial: under the rule's `options`
importSpecifier: "@example/db"
executorNames: [run]
planEvidence:
  directory: plans
  shapes: [distinct]
  embeddedScenarios:
    - id: jobs
      sql: SELECT DISTINCT id FROM jobs
```

Save `plans/jobs.json` with the matching SQL and a non-null plan.

```json
{ "sql": "SELECT DISTINCT id FROM jobs", "plan": [{ "Plan": { "Node Type": "Unique" } }] }
```

Put one PostgreSQL statement in each entry. Matching uses parsed SQL, so
keyword case and formatting can differ from the executor call. Copy the
entry's SQL exactly into the artifact, including whitespace.
Each SQL string and scenario ID must be unique. IDs use the same characters
as standalone markers. Regenerate the plan and update both SQL strings
when a statement changes. The check compares the saved SQL and checks for
a plan payload. It cannot verify how the plan was captured.

The usual import, executor and trusted tag settings select calls.
`unanalyzableSql` controls unresolved calls. Suppress an exception on the
executor statement with the usual next-line directive.

### Manifest-backed embedded markers

When CI captures plans live and commits no plan JSON, list one or more
manifest exports instead of `embeddedScenarios`. `directory` is optional
in that case. It stays required when `embeddedScenarios` is set. The two
checks are independent: configuring both reports each failure.

```yaml
# Partial: under the rule's `options`
importSpecifier: "@example/db"
executorNames: [query]
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: known-ids.mts
      binding: EXPLAIN_SCENARIO_IDS
```

```ts
import { query } from "@example/db";

query("/* plan-scenario: example */ SELECT DISTINCT id FROM items");
```

```ts
export const EXPLAIN_SCENARIO_IDS = ["example"] as const;
```

Each entry is a repository-relative file plus an exported binding. The
binding must be a closed array in that module whose final elements are strings:
elements may be string literals or spreads of bindings that are themselves
closed, in the same file or imported through a relative path, tsconfig alias
or workspace package. A binding may also be a pure derivation over closed
arrays with `.map`, `.flatMap` and `.filter`, including
nested calls. Call these methods on a module-scope `const` array name or
chain them on another derivation call. A nested call can also use an
array-valued callback parameter. Inline arrays such as `["ok"].map(id => id)`
work with or without parentheses, `as const` or `satisfies`. Array-valued row
fields such as `row.tags.map(...)` are unsupported.
Use arrow expressions over the element and captured elements with literals,
closed fields, conditionals, `===`/`!==`, `!`, `&&` and `||`. Interpolate only
strings in templates. Use booleans and numbers in comparisons or conditions,
for example `row => row.live ? "live" : "draft"`.
Intermediate arrays may hold object rows
whose fields feed the projection. Each import uses the importing file’s
project unless `--tsconfig` forces one config.
For a conditional workspace package export, Node16/NodeNext uses the importing
file’s emitted format: explicit `.mts`/`.mjs` files import, explicit
`.cts`/`.cjs` files require, and otherwise the nearest package manifest `type`
decides.
An unresolved spread reports the binding and file as a configuration error.
`as const`, parentheses, `satisfies` and type annotations are fine on any
binding in the chain. `export const NAME = [...]` and a same-file `const`
re-exported with `export { NAME }` are fine. The allowed ids are the union of
every listed array. Compose domain manifests from leaf arrays with
`[...LEAF_IDS, "own-id"]`, a pure derivation, or `Object.values(SHARDS).flat()`
(or `.flat(1)`, standalone or spread into an array) when `Object` is the real
global and `SHARDS` is a static object (or exported alias, local or imported,
with optional `as const` or `satisfies`) whose property values are static
arrays of string literals or names of static string arrays. Do not point
`binding` directly at an object, at `Object.values(SHARDS)` without `.flat()`,
at `.flat(...)` with an argument other than `1`, at a shadowed or modified
`Object`/`Array`, at an object with computed keys, spreads, accessors, methods,
or non-static values, at another unsupported call, a member access, a `let` or
parameter binding, an import that does not resolve, or a re-export from another
module (point at the module that declares the array or object). A cycle
between bindings is also an error. A later assignment, delete, or mutating
call on any array or object in the chain, such as `IDS[0] = "new"`,
`IDS.push("new")`, or `SHARDS.feeds.push("new")`, is the same incomplete result. This includes a nested row-field write or
delete, a nested mutating call, passing a mutable row or array to another function,
a computed mutating member, a computed member whose name cannot be determined
statically, a type-wrapped receiver, and a type-wrapped mutating member callee
(static or computed, such as `(LEAF.pop as () => string)()` or
`(LEAF["pop"] as () => string)()`). Type-wrapped call arguments (such as
`receive(LEAF as readonly string[])`) and type-wrapped member writes (such as
`(LEAF as string[]).length = 0`) are intentionally rejected conservatively as
incomplete because the analyzer cannot prove that a callee leaves the array
unchanged or that a member write does not alter it. The check does not run the
mutation.
An impure derivation callback is the same incomplete result and names that
callback.

For a string array `IDS`, both `publish(IDS.length)` and `publish(IDS[0])`
pass proven scalar values. Neither lets the callee change the manifest.
For an array of objects `ROWS`, `publish(ROWS[0])` lets the row escape.
The callee could change its fields, so the manifest is incomplete.

Those bindings, an id outside the
character set, a module that fails to parse, and a file that cannot be read are reported
as `incomplete` for `postgres-sql-statement-policy`. The message names the
file and binding, and for a nested failure the binding it was reached from.
The check never builds a partial id set and does not pass.

The marker is a block comment at the start of the embedded statement:
`/* plan-scenario: <id> */`. The id uses ASCII letters, digits, hyphens, or
underscores, with no extra text. A comment later in the statement does not
count. An extra `/*` left in the comment body, with no matching `*/`, is
not a marker. A `-- plan-scenario:` line comment is only for standalone SQL
files. A selected shape with no leading marker is a finding. A marker whose
id is missing from the union is a finding. Two markers on one shared
statement, such as conditional prefixes around the same SQL, are separate
findings. No `<id>.json` file is required. When token positions were
rewritten, the check reports the marker as unanalyzable instead of accepting
or rejecting it. With `--include-sql-verdicts`, that uncertainty abstains
only when a manifest applies to the query's shape and no saved-plan check
is a definite violation. A missing `embeddedScenarios` artifact stays a
violation. A shape the manifest does not cover stays proven-clear.

`scenarioManifests` requires configured executors, same as
`embeddedScenarios`. An empty list, an absolute path, a non-identifier
binding, or a duplicate file and binding is a configuration error.
