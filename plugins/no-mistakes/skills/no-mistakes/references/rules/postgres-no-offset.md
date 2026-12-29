# `postgres-no-offset`

## Source selection

If `check` warns that `include` or `options.include` matches no supported
sources, verify the project scope, globs and exclusions. Select JavaScript or
TypeScript, or configure a supported Rust, Python, C# or Swift driver at max
effort. Selecting PHP with a Doctrine executor does not enable PHP parsing.
Use `sqlInclude` for standalone SQL files.

## Executor choices

For `options?.query ?? defaultQuery`, select both the property name `query`
and the imported fallback name `defaultQuery`. Set `importSpecifier` to the
module exporting the callable type and fallback. The saved example keeps
the default `query` with `extraExecutorNames`:

```yaml
# Partial: under the rule's `options`
importSpecifier: "@db/psql"
extraExecutorNames: [defaultQuery]
executorTypeNames: [TransactionQuery]
executorFactoryNames: [beginTransaction, beginReplicaTransaction]
```

With replacement settings use `executorNames: [query, defaultQuery]`.
An imported options interface may declare `query?: TransactionQuery`.
A local factory wrapper can forward a configured factory through a single
unconditional return in an unreassigned, synchronous, zero-parameter module
function. Check `unprovenMemberQuerySites`
in JSON for the direct callee and the branch named by `reason` when a choice
cannot be proven. Give that branch an explicit configured type or import.

## SQL files

Select query files with `sqlInclude`. Python placeholders such as `OFFSET %s`,
`WHERE id = %(id)s`, `WHERE id IN %s` and escaped modulo (`id %% 2`) need no executor profile.
Use one marker style per statement. Native modulo expressions keep their meaning.
For SQL that still fails to parse, set `unanalyzableSql` to `fail` (default),
`advise` or `ignore`. Other statements in the file are still checked.

## Setup

`postgres-no-offset` at `low` supports literal SQL and bounded helper/builder
recovery; SQL-template interpolations in configured bind templates are values,
not SQL text. Unsupported shapes follow `unanalyzable`, and selected `.sql`
files retain their existing checks. See the
[bounded helper contract](../docs/postgres-facts/low-helper-recovery.md).

Applies to PostgreSQL files, configured TypeScript and JavaScript executors,
[configured Rust SQLx functions](../docs/configuration/rules.md#rust-sqlx-executors),
[configured Python executors](../docs/configuration/rules.md#python-psycopg-executors),
[configured C# Npgsql executors](../docs/configuration/rules.md#c-npgsql-executors),
and [configured Swift PostgresNIO executors](../docs/configuration/rules.md#swift-postgresnio-executors).

Scalar holes in parameterized tags remain value binds in every expression
position, including imported constants in `SELECT` and `CASE`. They retain
exact SQL evidence, so an `OFFSET` finding cannot be hidden by a constant hole.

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

A `projects: [<name>]` entry inherits
[`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when
that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`,
`executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`,
`schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and
`sqlInclude` may only narrow the project scope.

Flags executed PostgreSQL SQL that uses an `OFFSET` clause. Offset pagination
reads skipped rows again on every page and is usually the wrong default next to
cursor pagination, `LIMIT + 1`, `COUNT`, `EXISTS`, or `ROW_NUMBER()`.

The request boundary prepares the requested SQL facts once. This rule
borrows those facts, including source locations, instead of reading or parsing
source again. At max, unparseable embedded statements are skipped while recoverable sibling
statements remain checked; comments and prose are not clauses.

## Analysis

For a configured, bounded source selection, check preparation starts embedded
SQL extraction from files selected by the rule's `include`/`exclude` globs and
then follows resolved imports and re-exports only when an extracted SQL fact
records a pending imported binding, imported lock helper, or relative SQL
candidate. Those support files are parsed through the same request-owned source
store. Files outside that closure do not receive embedded SQL extraction, while
their ordinary requested graph facts remain available. This narrowing is used
only when `reportUnusedDisableDirectives: ignore` removes the independent SQL
suppression-audit consumer, and for a single SQL request sharing the session
source store, with a query annotation catalog, bounded scans, no annotation or
head-only mode, no SQL
identifier or integration-runner consumer, no Playwright plan, no literal or
transaction helper profiles, and no already populated request parse cache.
Unrestricted scans, mixed SQL requests, and other unsupported shapes retain
the broad preparation path. SQL files selected by `sqlInclude` retain their
existing behavior. The optimization changes fact preparation only; findings,
source locations, suppressions, and uncertainty policy are unchanged.

### Effort

`max` is the default and preserves helper, builder, alias, and finite-alternative
analysis. `low` checks SQL visible as a literal string or interpolation-free
template at a directly imported executor or a parameter with a configured imported
executor type, or through one immutable local const:

```ts
import { query } from "@example/db";
query("SELECT id FROM posts OFFSET 10");
const sql = `SELECT id FROM posts OFFSET 0`;
query(sql);
```

A local `const` wrapper that directly forwards its arguments to a configured
executor is also checked at calls to the wrapper. For example,
`const run = (text, values, ignored) => query(text, values)` preserves the SQL
and bind positions; `run('SELECT 1 OFFSET 1', [], null)` reports the offset.
Renamed parameters and an unused trailing parameter are supported. A wrapper
that trims, reorders, or drops an argument remains unresolved and retains the
`unanalyzableSql` policy.

Typed parameters support direct calls and `.query` calls, including renamed
bindings destructured from an inline object parameter type. The type must be a
reference to the configured named import; a same-named local type is insufficient.
Defaulted parameters and typed callback parameters use the same ownership
contract. Only helpers selected by `executorFactoryNames` exempt companion
receiver arguments; opaque helpers remain unknown even with a typed callback.
Supported factory results and declared type identities are described
in executor bindings.
These literal calls remain definite findings with `unanalyzable: ignore`.
Erased type references never create a function-declaration finding. Clear literal
calls stay clear under the default failure policy; dynamic SQL is reported at
its execution call, while a runtime executor escape is reported at that use.

Both efforts report those OFFSET clauses at their physical SQL locations.
Low also accepts `sql-template-strings` templates through their exact imported
default or `SQL` bindings, including aliases and namespace members. Their
interpolations become bind placeholders, not SQL fragments. One local constant
qualifies only when its builder is not mutated or passed to an unmodeled use.
SQL positions remain tied to the literal text, including multiline binds.
Low also performs [bounded helper and builder recovery](../docs/postgres-facts/low-helper-recovery.md).
Unmodeled helpers, untagged dynamic interpolation, other SQL tags, computed SQL,
further aliases, and executor forms without a direct ownership proof remain
unanalyzable. JavaScript escapes in SQL literals are also
unanalyzable at low; use an unescaped literal or select max. Low requires
embedded literal SQL to parse completely; malformed embedded SQL follows the same
uncertainty policy rather than being treated as clear.
Physical CRLF template line endings are accepted with JavaScript's LF
normalization; JavaScript escape sequences still follow the uncertainty policy.

```yaml
rules:
  - rule: postgres-no-offset
    scope: repository
    options:
      importSpecifier: "@example/db"
      executorNames: [query]
      effort: low
      sqlInclude: ["db/views/**/*.sql"]
      unanalyzable: advise
```

The shared `unanalyzable` policy accepts `report` (the default), `advise`, and
`ignore`. The legacy `unanalyzableSql: fail` spelling means `report`.
`report` fails on unsupported SQL, `advise` emits a non-failing advisory, and
`ignore` omits the residual diagnostic. Definite OFFSET violations remain
findings under every policy. Rewrite uncertain inputs as a direct literal or
one local const, or use max for inference. Low can report uncertainty that max
resolves clear, so compare definite findings separately from residuals.

Low-only requests skip the embedded JavaScript evaluator for this rule. Other
max-effort SQL consumers retain their required facts. SQL files selected by
`sqlInclude` keep their existing behavior at both efforts. Existing file and
line suppression directives also suppress low-effort findings and advisories.
No partner check is required because unsupported shapes remain explicit under
the selected policy.

At max, each complete SQL alternative
of a branching executor call is checked, up to 16 versions. An `OFFSET` in
only one path is still reported at its physical branch-fragment location;
all versions without OFFSET pass without an unanalyzable finding. Line
suppressions apply to those mapped locations. Opaque or over-cap calls retain
the unanalyzable behavior below.
An opaque falsy result from `condition && sqlFragment` followed by `??` stays
dynamic because the extractor cannot prove whether the fallback executes.
Passing a mutable SQL builder to an ordinary helper call without a verified
summary invalidates complete SQL across tracked aliases, including legacy
SQL fields. The same call evaluated in an `if` test, conditional test, or logical
left operand also clears the affected SQL prefix. Calls that remain dynamic use
the configured `unanalyzableSql` behavior.
A final template interpolation can mutate a fragment captured by an earlier
interpolation, because the tag receives those references after all expressions
run. Such calls stay dynamic and follow `unanalyzableSql`. Exact identities or
tracked alias groups distinguish captured objects from independent builders;
mutating a separate builder keeps every finite statement checked. A copied primitive
bind, an ordinary final bind, or an append to a fresh nested fragment keeps its
existing analysis. Static sibling calls still report OFFSET at the original
branch line, including when other calls become dynamic.
Pure identifier rebinding in the final interpolation keeps the earlier captured
fragment checked, including its OFFSET. Later reads can recover the replacement
while its snapshot remains available under the existing alias rules.
An assignment whose right-hand side mutates or escapes a builder still follows
`unanalyzableSql`.
This also applies when an append or mutating helper consumes the builder returned
by the assignment.

```yaml
rules:
  - rule: postgres-no-offset
    scope: repository
    options:
      include: ["src/**/*.ts"]
      exclude: ["src/generated/**"]
      sqlInclude: ["db/views/**/*.sql", "db/migrations/**/*.sql"]
      importSpecifier: "@example/db"
      executorNames: [query, read, write]
      unanalyzableSql: fail
```

`importSpecifier` has no default. `executorNames` defaults to `query`, `read`,
and `write` only when `importSpecifier` is configured.
`unanalyzableSql` defaults to `fail` (`fail`, `ignore`, or `advise`; other values are a
configuration error).

An object or array destructuring assignment invalidates any earlier SQL
alternatives for the identifiers it overwrites. Until a fresh static assignment
is recoverable, the call follows `unanalyzableSql` instead of checking stale
SQL from before the assignment.

Counterexample: `query(\`SELECT id FROM posts OFFSET 10\`)`. Interpolated
offsets such as `OFFSET ${limit}`are findings once the template becomes`OFFSET
sql_placeholder_1`.
A same-file const string or unwritten object member spliced into that template
is checked as if it were written in place.

```ts
import { query } from "@example/db";

export function page() {
  return query(`SELECT id FROM posts ORDER BY id DESC OFFSET 10`);
}
```

Fix: page with a cursor, `LIMIT + 1`, `COUNT`, `EXISTS`, or `ROW_NUMBER()`
instead of `OFFSET`.

```ts
query(`SELECT id FROM posts ORDER BY id DESC LIMIT $1`, [limit + 1]);
```

String literals that mention the word "offset" are not findings.

Outside query templates, use `no-mistakes-disable-next-line postgres-no-offset` or
`no-mistakes-disable-line` for a one-off, or `no-mistakes-disable-file`
when a whole file is an intentional exception.

### Unanalyzable inputs

Inputs this rule cannot prove are
never treated as clean; they follow `options.unanalyzable`.

- At max: executor calls whose SQL has no complete recovered alternative or
  exceeds the 16-alternative cap (an opaque helper result, a mutated builder).
  At low: untagged interpolated SQL or unmodeled tags, computed SQL, aliases beyond one `const`,
  JavaScript escapes in literals, and embedded SQL that does not parse
  completely. Unparseable embedded statements at max are skipped while recoverable
  siblings stay checked.
  At both: a Python query with bind arguments that does not parse once its
  markers are parameters, such as `name IS %s` or `id IN%s` for `psycopg2`. See
  [Python executors](../docs/configuration/rules.md#python-psycopg-executors) for
  the forms to write instead.
  - `report` (default): at max, fails with `executed SQL is not statically
    recoverable, so an OFFSET in a dynamic SELECT cannot be ruled out` (target
    `unanalyzable`). At low, fails with `SQL is unanalyzable at effort low, so an OFFSET cannot be ruled out`.
  - `advise`: a non-failing advisory with target `offset` explaining what could not be read and how to fix it. At max it uses the rule's unrecoverable SQL sentence for unreadable or fragmented SQL, or a plain sentence for parse or truncation errors. At low it includes the `SQL is unanalyzable at effort low` guidance. Raw residual reason codes remain in `sqlVerdicts[].residualReasons` when `--include-sql-verdicts` is passed.
  - `ignore`: omitted.

  Definite `OFFSET` clauses remain findings under every policy.

## Why and when

Use this rule for APIs and workers where offset pagination becomes slower and
less stable as rows are inserted or deleted between requests.

## What it catches/requires

`TABLE posts OFFSET 10` is an executed query with an OFFSET clause and is
reported at the OFFSET keyword, just like a SELECT query.

Executed, statically recoverable PostgreSQL SQL must not contain `OFFSET`.
`.sql` files are checked only when `sqlInclude` matches them. Interpolated
offsets are checked after placeholder normalization at max; prose is ignored.
At max, unparseable embedded statements are skipped; at low, unparseable embedded executor
SQL follows the uncertainty policy. At both efforts, selected `.sql` files report parse failures
according to `unanalyzableSql` while recoverable siblings
remain checked. `OFFSET 0` asks for a `MATERIALIZED` CTE. Any other offset
asks for cursor pagination, `LIMIT + 1`, `COUNT`, `EXISTS`, or `ROW_NUMBER()`.

### Unanalyzable SQL

[How dynamic SQL affects OFFSET findings](postgres-no-offset-dynamic.md)

## Options and defaults

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

`include` and `exclude` select source files. `sqlInclude` defaults to `[]`,
so `.sql` files are not scanned unless a glob selects them. `importSpecifier`
has no module default, and `executorNames` defaults to `[query, read, write]`
only when `importSpecifier` is configured.
`unanalyzableSql` defaults to `fail`. At maximum effort, an intact fragment
such as ``q.append(sql` ORDER BY id OFFSET 0`)`` can still report an offset when
the whole executor call is dynamic. After an opaque append, leading whitespace
in `q.append(" OFFSET 10")` proves that `OFFSET` starts a new token. A static
prefix within an opaque concatenation such as
`q.append(" OFFSET 10 " + suffix)` also needs a separator before the unknown
text so that it cannot extend the offset expression's final token.
Query tails beginning with `GROUP BY` or `HAVING` can be checked along with any
complete statements that follow them.
`ignore` suppresses the uncertainty about
the rest of the call. The SQL verdict report includes a per-rule count of
executor sites with unresolved checks.

`OFFSET 0` is reported as an optimizer fence: use a `MATERIALIZED` CTE
(`WITH x AS MATERIALIZED (...)`). Any other offset keeps the pagination
message.

### Executor configuration

[Executor selection and configuration](postgres-no-offset-executors.md)

## Valid example

```sql
-- db/views/recent.sql
CREATE VIEW view_recent_orders AS
WITH o AS MATERIALIZED (SELECT id, account_id FROM orders WHERE id > '0190')
SELECT o.id FROM o JOIN accounts a ON a.id = o.account_id;
```

```ts
import { query } from "@example/db";

export function page(limit: number) {
  return query(`SELECT id FROM posts ORDER BY id DESC LIMIT $1`, [limit + 1]);
}
```

## Counterexample

```sql
-- db/views/recent.sql
CREATE VIEW view_recent_orders AS
SELECT * FROM (SELECT id, account_id FROM orders WHERE id > '0190' OFFSET 0) o
JOIN accounts a ON a.id = o.account_id;
```

```ts
import { query } from "@example/db";

export function page() {
  return query(`SELECT id FROM posts ORDER BY id DESC OFFSET 10`);
}
```

## Fix

Replace `OFFSET 0` with `WITH x AS MATERIALIZED (...)`. For any other offset,
use a cursor predicate with a deterministic order, or use `LIMIT + 1`,
`COUNT`, `EXISTS`, or `ROW_NUMBER()` when that is the actual query need.
For an `unanalyzable` finding, make the executed SQL statically recoverable or
set `unanalyzableSql: ignore`.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Outside query templates, use `no-mistakes-disable-next-line postgres-no-offset` or
`no-mistakes-disable-line` (including for `unanalyzable` findings, which point
at the executor call); use the file directive only for an intentionally
offset-based reporting query.

An `OFFSET` in the text of a local constant or a named import is reported on the
line of the `${…}` hole that inserts it, so put the directive there. Text written
after the hole keeps its own line.

A constant appended conditionally (`if (on) statement.append(FRAGMENT)`) depends
on how it is written. A `sql`-tagged fragment is reported on the append line. A
plain template literal or quoted string is reported where its declaration writes
the text. Put the directive on the line that the finding names.

A member of a namespace import (`constants.TAIL`) is reported in the module that
declares it, so put the directive there.

SQL recovered from an imported helper is reported in the helper's module at the
helper's line. A directive in the helper's file suppresses it, and so does a
directive in the calling file (file-level, on the executor call, or on the
imported-helper call).

## Related rules

[`postgres-lock-ordering`](postgres-lock-ordering.md) covers multi-row locks;
[`postgres-require-query-annotation`](postgres-require-query-annotation.md)
keeps executed SQL identifiable in logs.

## Statement coverage and locations

See [statement coverage and locations](postgres-no-offset-coverage.md).

## Invalid UTF-8

Both efforts decode executor source and standalone SQL lossily. Both skip a
standalone SQL file that disappeared after selection and propagate other read
errors. Low effort routes malformed embedded SQL through `unanalyzableSql`.
Both efforts apply `unanalyzableSql` to malformed standalone SQL.

## Preview a guarded lookup baseline replacement

When one placeholder statement expands into concrete rows, run a read-only
check and select the affected file. Exit 1 is expected for new or stale sites.

```sh
no-mistakes check --root . --format json > report.json
jq --arg file probe.ts '
  def offsets: map(select(.kind == "advisory:postgres-no-offset" and .file == $file));
  .baselineRatchet | {stale: (.stale | offsets), candidates: (.new | offsets)}
' report.json
```

Compare each candidate's line, message and fingerprint with the source diff.
Variants at one OFFSET can share a fingerprint for the complete statement
set. Keep their multiplicity. A stale fingerprint cannot establish which
rows the old query intended. To approve only this replacement, edit the
baseline entries for the reviewed file, replacing the stale count with the
reviewed counts grouped by kind, file and fingerprint. Rerun the full check.
Use `--write-baseline --allow-growth` only after reviewing all growth.

## Tagged executors

Use this rule option block for a parameterized tag that also builds fragments.

```yaml
# Partial: under the rule's `options`
importSpecifier: "@example/driver"
executorNames: [sql]
executorFactoryNames: [SQL]
executorSyntax:
  taggedTemplates: true
  globalExecutors: [Runtime.sql]
  rawQueryMethods: [unsafe]
  transactionMethods: [begin]
```

The factory may be called or constructed with `new`. With `taggedTemplates`,
the selected executors run templates and ordinary calls build fragments.
Use a separate rule instance for ordinary call executors. Global paths are
static and case sensitive. Raw methods execute their first argument. The first
parameter of the last inline transaction callback inherits the executor.
All syntax lists default to empty and tagged execution defaults to off.
