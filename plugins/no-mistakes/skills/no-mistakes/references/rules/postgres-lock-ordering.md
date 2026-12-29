# `postgres-lock-ordering`

The rule checks lock ordering in JavaScript and TypeScript executor calls.
At maximum effort it also checks Rust calls through configured SQLx
executors. Standalone SQL files are outside this rule’s scope.

Parameterized value holes, including imported numeric constants inside
appended helpers, retain a single `$N` sequence across the complete statement.
Statement-form `.append()` and `.append()` of raw string text preserve that
SQL text. Known SQL is parsed normally; a genuinely unresolved fragment stays
opaque rather than producing a parse error from a substituted fragment.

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

Flags executed PostgreSQL SQL that takes a `FOR UPDATE` lock with a multi-row
predicate (`IN` or `= ANY`) but no `ORDER BY` and no `SKIP LOCKED`. Two
transactions that lock the same rows in opposite order can deadlock (ABBA).
SQL whitespace and comments between `FOR` and `UPDATE` do not exempt the lock.

The rule consumes request-prepared PostgreSQL embedded-SQL facts and
`extract_locking_select_metadata`. It does not re-parse TypeScript in the rule
engine.

Every complete SQL alternative
of a branching executor call is judged independently, up to 16 versions.
Numeric literal ternaries in template holes (for example, `$${lower ? 4 : 3}`)
recover the same SQL alternatives as string literals (`$${lower ? "4" : "3"}`).
If only one path omits the required `ORDER BY`, that path is still reported;
an ordered sibling cannot make it safe. All safe versions pass without an
unanalyzable finding. Findings preserve physical branch-fragment locations for
suppressions. Opaque or over-cap calls retain the behavior below.

```yaml
rules:
  - rule: postgres-lock-ordering
    scope: repository
    options:
      include: ["src/**/*.ts"]
      exclude: ["src/generated/**"]
      importSpecifier: "@example/db"
      executorNames: [query, read, write]
      safeDirective: deadlock-safe
      unanalyzableSql: fail
```

The following block is an extended reference of catalog-backed prefix checks.
Valid and Counterexample execute the Options example above; an empty
`schemaCatalogPath` catalog would itself fail the ordered `FOR UPDATE`.

```yaml
rules:
  - rule: postgres-lock-ordering
    scope: repository
    options:
      importSpecifier: "@example/db"
      schemaCatalogPath: db/schema.json
```

`importSpecifier` has no default. `executorNames` defaults to `query`, `read`, and `write` only when `importSpecifier` is configured. `safeDirective` defaults to `deadlock-safe`.
`unanalyzableSql` defaults to `fail` (`fail`, `ignore`, or `advise`; other values are a
configuration error).
Canonical key checks can use migration definitions and need observed index
state. Supply an optional repository-relative `schemaCatalogPath` or a live
connection via `--connection-env` / `connectionEnv` for observed evidence.
Without it, SQL-only lock-order checks still run.
[Optional schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)

A multi-row lock whose relations are all absent from that catalog does not
fail the unique-key check. A placeholder or a closed set of names the catalog
does not list is not evidence that the `ORDER BY` is wrong. Check each
recovered name, and report only when a name the catalog does contain lacks
the key order. A `FOR UPDATE OF` list that names both a catalog relation and
an unknown relation still fails closed. A placeholder whose source position
was recovered still reports the interpolated-relation finding.

Counterexample: ``query(`SELECT * FROM t WHERE id = ANY($1) FOR UPDATE`)`` without `ORDER BY` or `SKIP LOCKED`. Unparseable `FOR UPDATE` SQL is a
separate diagnostic so lock statements stay parseable.

```ts
import { query } from "@example/db";

export function lockRows(ids: string[]) {
  return query(`SELECT * FROM t WHERE id = ANY($1) FOR UPDATE`);
}
```

Fix: add `ORDER BY` so every locker visits rows in the same order, add
`SKIP LOCKED` when skipping already-locked rows is correct, or put a
`/* deadlock-safe: ... */` comment on the statement, or `-- deadlock-safe` in the SQL text, when a unique key makes the lock single-row. A marker must
be in an actual comment; comment-like text inside a JS or SQL string is inert.

```ts
query(`SELECT * FROM t WHERE id = ANY($1) ORDER BY id FOR UPDATE`);
query(`SELECT * FROM t WHERE id = ANY($1) FOR UPDATE SKIP LOCKED`);

/* deadlock-safe: single row via unique key */
query(`SELECT * FROM t WHERE id = ANY($1) FOR UPDATE`);
```

For complete SQL alternatives, a configured `safeDirective` inside branch SQL
authorizes only versions containing that comment. A marker in a shared SQL
prefix applies to every version that includes the prefix. An executor-level
source comment covers all alternatives of that invocation.

In TypeScript, the marker can also stand above the statement that writes the
SQL, such as the `return` of a builder function or the declaration of a
constant:

```ts
function lockAccounts(ids: string[]) {
  /* deadlock-safe: caller orders batch keys */
  return sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
}
await query(lockAccounts(ids));
```

It waives that SQL wherever this file runs it, and no other builder's SQL. When
several statements write one query, such as a later `.append(...)`, each needs a
marker. Put the marker above the executor call instead when the SQL comes from
another file, or when two constants are declared on one line. A marker above a
statement that calls two builders covers the first only.

A concise arrow builder, such as ``const build = (ids) => sql`...` ``, takes the
marker above its declaration. A `/* */` marker trailing the statement that writes
the SQL, as in ``return sql`...`; /* deadlock-safe: ... */``, is read too. A `//`
comment is not a marker. These places are not read:

- Above an arrow that runs the query itself, as in
  ``const run = (ids) => query(sql`...`)``. Put the marker inside the call, on the
  line above the SQL.
- Above a constant written as a template literal without a tag that has a
  `${...}` hole. Put the marker above the executor call.

Outside query templates, use `no-mistakes-disable-next-line postgres-lock-ordering` or
`no-mistakes-disable-line` for a one-off, or `no-mistakes-disable-file`
when a whole file is an intentional exception.

## Why and when

Use this rule for worker or request code that locks several rows by ID, where
concurrent transactions can visit the same set in different orders.

## What it catches/requires

See [details](postgres-lock-ordering-proof.md).

## Options and defaults

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

`include` and `exclude` select source files. `importSpecifier` has no default, `executorNames` defaults to `[query, read, write]` only when `importSpecifier` is configured, and
`safeDirective` defaults to `deadlock-safe`. `unanalyzableSql` defaults to
`fail`; `ignore` skips dynamic calls without recovered SQL text instead of
reporting them. `schemaCatalogPath` defaults to
unset; set it to a catalog generated with [`no-mistakes postgres catalog`](../docs/cli/postgres.md) to enable the catalog
exact-prefix requirement.

### Executor configuration

Omitting `importSpecifier`, `executorNames`, and `extraExecutorNames` is a configuration error. `extraExecutorNames` alone selects `[query, read, write]` plus those extras.
Set `importSpecifier` to your database module or list `executorNames` explicitly.
Use `executorNames: []` without a module to select no executor calls and retain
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

Omitting `importSpecifier`, `executorNames`, and `extraExecutorNames` is a configuration error. Set `executorNames: []` without
`importSpecifier` to explicitly skip executor calls (including `.query`).
A configured module or explicit `query` enables `.query` members. A configured module also recognizes
its transaction helpers. Native SQL and recovered SQL-builder fragments retain
their existing scopes.

## Valid example

```ts
import { query } from "@example/db";

export function lockRows(ids: string[]) {
  return query(`SELECT * FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE`);
}
```

## Counterexample

```ts
import { query } from "@example/db";

export function lockRows(ids: string[]) {
  return query(`SELECT * FROM jobs WHERE id = ANY($1) FOR UPDATE`);
}
```

## Fix

Add deterministic `ORDER BY`, use `SKIP LOCKED` for a work queue, or document
why a unique-key lookup is effectively single-row with the configured safe
directive. For an `unanalyzable` finding, make the executed SQL statically
recoverable, add the safe directive, or set `unanalyzableSql: ignore`.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. At max it evaluates executor calls in TS/JS (up to 16 finite SQL alternatives per call). It does not read `.sql` files.

### Unanalyzable inputs

Executor calls without statically recovered SQL follow `options.unanalyzable`:

- `report` (default): a finding explains that a possible `FOR UPDATE` lock and
  its row order cannot be checked for ABBA deadlocks.
- `advise`: a non-failing advisory explaining what could not be read and how to fix it (using the rule's `FOR UPDATE` unrecoverable SQL sentence for unreadable SQL). With a catalog, `catalog-key-order` is included in `target`. Raw residual reason codes remain in `sqlVerdicts[].residualReasons` when `--include-sql-verdicts` is passed.
- `ignore`: omitted.

The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore`
keep their names.

An appended fragment that stays unresolved is not recovered SQL and is not
rewritten into a `sql_placeholder_N`. Only the verified statement prefix before
the fragment is published; joining a missing predicate to a later `AND` would
fabricate invalid SQL. The complete pending template retains the suffix for
successful helper recovery. An identifier hole stays a placeholder and retains
the text after it. The rule still checks visible `FOR UPDATE` clauses in the
recovered prefix. The default uncertainty finding applies only to dynamic
calls without recovered text. Under `advise`, the unproven tail can also
produce an advisory.

Recovered SQL containing `FOR UPDATE` that fails to parse always produces an
`unparseable` finding, including under `ignore` and `advise`. That SQL may hold
a lock whose row order cannot be judged; hiding it would silently lose recall.
Rewrite it as valid, statically recoverable SQL, or use a justified safe directive
or suppression. Definite lock-order violations also remain findings under every
policy. `ignore` only skips dynamic calls without recovered SQL; it does not silence
recovered lock SQL parse failures.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Outside query templates, use `no-mistakes-disable-next-line postgres-lock-ordering` or
`no-mistakes-disable-line` (including for `unanalyzable` findings, which point
at the executor call); reserve the file directive for a file whose locking
contract is enforced elsewhere.

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

## Related rules

[`postgres-no-offset`](postgres-no-offset.md) covers inefficient pagination;
[`postgres-require-query-annotation`](postgres-require-query-annotation.md)
ensures lock statements remain identifiable in query logs; and
[`postgres-conflict-ordering`](postgres-conflict-ordering.md) requires shared
multi-row conflict writers to use the same catalog order.

## Generated catalogs

[`postgres catalog`](../docs/cli/postgres.md) observes PostgreSQL directly. This rule
accepts both its `complete` and `ordering` coverage, and reports identical findings
for either. Ordering coverage emits only independent ordering facts. It retains invalid/not-ready/non-live index state;
those indexes cannot prove order. Unsupported custom operator classes/collations remain
in the JSON but fail closed for canonical proof. Deferrable unique indexes cannot
be conflict arbiters, although supported valid keys can still prove lock order.
An ordering catalog declares its coverage and cannot satisfy rules requiring
complete schema metadata; a complete catalog satisfies every catalog rule.

### Stale SQL suppressions

Aggregate `check` audits `no-mistakes-disable-next-line` comments inside
statically recovered executor SQL, as well as native SQL and host comments.
When the statement becomes accepted, remove its stale directive; otherwise
`unused-disable-directive` identifies the physical comment line. A directive
that still suppresses a finding remains used. Unexecuted SQL examples are not
executor SQL. See [suppression hygiene](../docs/configuration/suppressions.md).

## Invalid UTF-8

The rule reads SQL from executor calls in application source. Source text
is decoded lossily, so a stray byte alone does not drop a file.

## Rust SQLx files

With `importSpecifier: sqlx`, `.rs` files that `include` selects are checked per
statement. In Rust and TypeScript, put a `/* deadlock-safe: reason */` block
comment directly above the statement, inside the call, or trailing the statement.
When a Rust SQLx query is built in one statement and awaited in a later one, a
marker on either the construction statement or every proven `.await` statement of
that query waives it.
A marker above a wrapped statement applies to the first outer executor.
A trailing marker applies to the outer executor that finishes last. A nested
executor needs its own marker. Neither placement crosses a function boundary
or a blank line.
Source `//` comments are not directives. SQL comments stay local to the
alternatives containing them.
`unanalyzableSql` decides what a gap costs, as it does for TypeScript: `fail`
(default) reports it as an error, `advise` records an advisory and `ignore`
drops it. A gap is dynamic SQL (an `unanalyzable` finding on the statement) or a
whole file that cannot be analyzed: a Rust parse error or missing SQL facts.
With `fail`, the rule reports the file once on line 1 as `unanalyzable`.
Ordering across awaited helper calls is not judged: each statement stands alone.
