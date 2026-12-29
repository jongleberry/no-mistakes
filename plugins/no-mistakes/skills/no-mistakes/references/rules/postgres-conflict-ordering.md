# `postgres-conflict-ordering`

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

The rule checks SQL files selected by `sqlInclude` and embedded SQL in
JavaScript and TypeScript. At maximum effort it also checks Rust calls
through configured SQLx executors.

For Rust at max effort, set `importSpecifier: sqlx`, list SQLx functions in `executorNames`, and select Rust paths with `include` and `exclude`.

Numeric constants in parameterized SQL tags remain value binds, including
inside `LIMIT` and table-valued function arguments such as `generate_series`.
They do not make a reconstructed statement opaque. Conflict checks and
suppression usage therefore still apply to the complete statement.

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

Requires every analyzable multi-row `INSERT … ON CONFLICT` to acquire unique-index
conflict locks in the committed schema catalog's canonical key order. It prevents
two writers from visiting the same conflicting rows in different orders.

## Why and when

Enable this for production writers that can insert several rows per statement
and may run concurrently, especially queue consumers, retry paths, and
backfills. It complements replay safety: `ON CONFLICT` can avoid duplicate rows
while still deadlocking if concurrent statements acquire the same index locks
in incompatible orders.

## Options and defaults

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

```yaml
rules:
  - rule: postgres-conflict-ordering
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      include: ["backend/**/*.ts"]
      sqlInclude: ["backend/queries/**/*.sql"]
      importSpecifier: "@example/db"
      executorNames: [query, read, write]
      unanalyzableSql: fail
      safeDirective: deadlock-safe
```

When `read` is reserved for read-only SQL, it cannot create `INSERT … ON CONFLICT`
conflicts. Select the writer executors and acknowledge that omission:

```yaml
rules:
  - rule: postgres-conflict-ordering
    scope: repository
    options:
      importSpecifier: "@example/db"
      executorNames: [query, write]
      excludeExecutorNames: [read]
      schemaCatalogPath: db/schema.json
      include: ["backend/**/*.ts"]
```

This checks calls through `query` and `write`. The `read` executor does not
participate in conflict-ordering checks, and its exclusion acknowledges the
intentional omission even when scoped files import and call it. Exclusions may
accompany `executorNames`; only combining `executorNames` with
`extraExecutorNames` is a configuration error. Remove the exclusion if scoped
files never import and call `read`, because it would produce an unused-entry
warning.

The rule uses key definitions and order from migration replay when configured.
Set `schemaCatalogPath` to a repository-relative catalog or use a live
connection (`--connection-env` on the CLI, `connectionEnv` in Node) to supply
index validity and readiness. Without observed index state, the rule skips the
canonical ordering check with a warning.
[Optional schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)

`sqlInclude` is
opt-in (default `[]`) and adds static `.sql` query files. Typed executor calls
require an explicit `importSpecifier` or `executorNames`. Trusted tags recover SQL
text only after the executor has been selected.
`importSpecifier` defaults to empty; when configured without explicit names,
`executorNames` defaults to `[query, read, write]`. Transaction helpers and
`.query(...)` calls use the shared typed-executor facts.

`unanalyzableSql` defaults to `fail`; set it to `ignore` only while an explicit
exception is being removed. `safeDirective` defaults to `deadlock-safe`.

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
A configured module or explicit `query` enables `.query` members. A configured module also recognizes
its transaction helpers. Native SQL and recovered SQL-builder fragments retain
their existing scopes.

## What it catches

See [details](postgres-conflict-ordering-proof.md). Sources that provably yield at most
one row need no `ORDER BY`, including inner/cross joins where top-level `AND` equalities
in `WHERE` and `ON` pin every column of a catalog unique key on every joined table (see
[single-row sources](postgres-conflict-ordering-proof.md#single-row-sources-and-constant-keys));
outer joins, `OR` predicates, non-unique join columns, and partly pinned keys stay
multi-row. The same proof follows CTEs without recursion. For example,
`UPDATE orders SET updated_at = now() WHERE id = $1 RETURNING id` yields at most
one row when `id` is the primary key. Filtering on a non-unique `customer_id`
can return several orders. An `UPDATE ... FROM` or `DELETE ... USING` can match
several input rows per target, but returns each modified target only once.

Default-on finding changes are
separate from the opt-in SQL verdict ledger and are listed in
the migration note.

An `INSERT ... SELECT unnest(enum_range(...)) ON CONFLICT DO NOTHING` can
produce several rows. Its omitted conflict target violates this rule even when
the current catalog lists just one unique key. The finding establishes the
policy violation; it does not establish that a deadlock occurred. On the SQL
verdict ledger, that targetless clause stays a violation when a trailing
interpolation leaves an opaque tail. An order finding in the same situation
still abstains. See [SQL verdicts](../docs/postgres-sql-verdicts.md).

## Valid example

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "rss_feed_item_categories": {
      "indexes": {
        "idx_rss_feed_item_categories__item_category_lower": {
          "accessMethod": "btree",
          "unique": true,
          "primary": false,
          "constraintBacked": false,
          "valid": true,
          "ready": true,
          "keys": [
            {
              "expression": "rss_feed_item_id",
              "descending": false,
              "nullsFirst": false
            },
            {
              "expression": "lower(category_text)",
              "descending": false,
              "nullsFirst": false
            }
          ],
          "includedColumns": [],
          "predicate": null
        }
      }
    }
  }
}
```

```sql
-- backend/queries/upsert.sql
INSERT INTO rss_feed_item_categories (rss_feed_item_id, category_text)
SELECT input.rss_feed_item_id, input.category_text
FROM unnest($1::uuid[], $2::text[]) AS input(rss_feed_item_id, category_text)
ORDER BY input.rss_feed_item_id, lower(input.category_text), input.category_text
ON CONFLICT (rss_feed_item_id, (lower(category_text))) DO NOTHING;
```

Here the catalog's unique index begins with `rss_feed_item_id` and then
`lower(category_text)`. The final `category_text` tie-breaker is allowed after
the required key prefix.

## Counterexample

This target identifies the same unique-key set but reverses the lock order:

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "edges": {
      "indexes": {
        "edges_unique": {
          "accessMethod": "btree",
          "unique": true,
          "primary": false,
          "constraintBacked": false,
          "valid": true,
          "ready": true,
          "keys": [
            {
              "expression": "left_id",
              "descending": false,
              "nullsFirst": false
            },
            {
              "expression": "right_id",
              "descending": false,
              "nullsFirst": false
            }
          ],
          "includedColumns": [],
          "predicate": null
        }
      }
    }
  }
}
```

```sql
-- backend/queries/upsert.sql
INSERT INTO edges (left_id, right_id)
SELECT input.left_id, input.right_id
FROM unnest($1::uuid[], $2::uuid[]) AS input(left_id, right_id)
ORDER BY input.left_id, input.right_id
ON CONFLICT (right_id, left_id) DO NOTHING;
```

## Fix

Write both the target and source order in the catalog order:

```sql
ON CONFLICT (left_id, right_id) DO NOTHING
```

When external serialization makes a multi-row write deadlock-safe, put a
`/* deadlock-safe: ... */` comment on the statement or `-- deadlock-safe` in the
SQL text.

In TypeScript, the marker can also stand above the statement that writes the
SQL, such as the `return` of a builder function or the declaration of a
constant:

```ts
function upsertItems(ids: string[]) {
  /* deadlock-safe: caller orders batch keys */
  return sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
}
await query(upsertItems(ids));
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

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. At max it evaluates executor calls in TS/JS (helpers, builders, and up to 16 finite SQL alternatives per call) and SQL files selected by `sqlInclude`.

### Unanalyzable inputs

Inputs this rule cannot prove are never treated as clean; they follow `options.unanalyzable`.

- Inputs this rule cannot prove: recovered dynamic SQL without complete alternatives whose static fragments identify an `INSERT`, an opaque executor argument such as `write(assembleWriter())`, `INSERT ... ON CONFLICT` SQL that fails to parse, a `SELECT *` that cannot be expanded in a multi-row `INSERT ... ON CONFLICT` (anything other than a single `unnest(...)` of one-dimensional scalar arrays), and an exhausted exploration budget (retained complete alternatives are still checked, even under `ignore`). Dynamic SQL that is not an `INSERT` is outside the rule, not unanalyzable. They follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. target `unanalyzable-sql` with `keep INSERT ... ON CONFLICT SQL statically parseable so canonical ordering can be checked`.
  - `advise`: a non-failing advisory with the same reason.
  - `ignore`: omitted.

  Definite violations remain findings under every policy. The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore` keep their names.


Unparseable native `INSERT ... ON CONFLICT` statements selected by `sqlInclude`
emit non-failing advisories under `unanalyzableSql: advise`, including when no
executor calls are selected. Valid sibling statements still receive ordinary
conflict-ordering findings.

## Dynamic SQL and suppression

Each complete SQL alternative
of a branching executor call is checked independently within the exploration budget.
An `ORDER BY` appended on only one path cannot establish conflict ordering on
the path that omits it. Every version that is a full INSERT receives the
ordinary catalog check; a non-INSERT version stays outside this rule.
Findings retain branch-fragment source locations for suppressions.
When append exploration reaches its budget or samples a loop, retained complete
alternatives still receive the catalog check, including with
`unanalyzableSql: ignore`. The unexplored residual remains unknown: the report policy (`unanalyzableSql: fail`)
emits one unknown-SQL finding per executor call and `advise` retains an advisory,
even when a retained alternative already proves an ordering violation.

Recovered dynamic SQL without complete alternatives whose static fragments identify an `INSERT` fails closed
by default because an interpolation can add or alter its conflict clause and
row order. An opaque configured executor argument (`read(assembleWriter())`,
`write(...args)`, or `query(...args)` by default), as well as an opaque member
call (`client.query(assembleWriter())`), also fails closed by default: there is no recoverable
statement, so a zero-finding run cannot mean the writer was checked.
Statement-level `sql-template-strings` mutation chains — initialize a bound
statement, `append` recoverable fragments, then `read`/`write` it — are
analyzed when those fragments are static, including a same-file helper whose
body is a straight-line `const`/`let` plus `.append` chain ending in
`return` (`write(buildExpireQuery())`). Complete `WITH` text is classified by
the final top-level `SELECT`/`INSERT`/`UPDATE`/`DELETE`/`MERGE` after
balanced CTE definitions; catalog ordering runs only when that recovered
statement is a full `INSERT`/`UPSERT`. An `INSERT` that appears only inside
a CTE does not make a final `UPDATE` an insert. Incomplete `WITH` prefixes
and opaque helpers, or imported helpers the resolver cannot prove (see
PostgreSQL fact sources),
stay fail-closed. Kind-only recovery never
fabricates SQL. Conditional static appends keep the legacy recovered base SQL
and `Dynamic` kind, but publish complete versions when every path is static.
If a path cannot be recovered, a recovered non-`INSERT` SELECT/UPDATE stays
outside this rule while recovered `INSERT` fails closed. Sequential recovered
`INSERT … ON CONFLICT` gets the ordinary catalog ordering check. Unbound,
spread, or otherwise opaque append arguments preserve a recovered leading
statement as dynamic: leading `INSERT` stays fail-closed, while leading
`SELECT`/`UPDATE` remains outside this rule. A wholly opaque executor argument
still fails closed. Make the statement static, use `unanalyzableSql: ignore`
for a temporary scoped rollout exception, or add a SQL comment or a source block comment such as
`/* deadlock-safe: single ordered source */` only when the ordering is
enforced outside the analyzable statement. In TypeScript and Rust, place it
directly above the statement for the first outer call, after its final line
for the outer call that finishes last, or inside the intended call. For a Rust
SQLx query built in one statement and awaited in a later one, a marker on either
the construction statement or every proven `.await` statement of that query
waives it. Nested
calls need their own marker. A blank line or a function boundary ends the scope. A SQL marker applies only to alternatives containing it.
The rule still ignores recovered dynamic SQL outside `INSERT` statements.

Outside query templates, use `no-mistakes-disable-next-line postgres-conflict-ordering` or
`no-mistakes-disable-line` for a one-off. Prefer repairing the writer or a
specific `safeDirective` explanation over a file-level suppression.

Prepared conflict locations are required for conflict-bearing SQL, including
`INSERT` inside a SELECT-rooted CTE. If they are missing, finding
projection returns a contextual analysis error; the optional verdict ledger
abstains with `missing-prepared-sql-facts`. Neither path parses SQL again or
certifies the call as clear.

## Helper attribution

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

## Related rules

[`postgres-lock-ordering`](postgres-lock-ordering.md) applies the same optional
catalog key-prefix requirement to multi-row `FOR UPDATE` readers.

## Generated catalogs

[`postgres catalog`](../docs/cli/postgres.md) observes PostgreSQL directly. This rule
accepts both its `complete` and `ordering` coverage, and reports identical findings
for either. Ordering coverage emits only independent ordering facts. It retains invalid/not-ready/non-live index state;
those indexes cannot prove order. Unsupported custom operator classes/collations remain
in the JSON but fail closed for canonical proof. Deferrable unique indexes cannot
be conflict arbiters, although supported valid keys can still prove lock order.
An ordering catalog declares its coverage and cannot satisfy rules requiring
complete schema metadata; a complete catalog satisfies every catalog rule.

## Invalid UTF-8

Source text this rule reads, including standalone SQL, is decoded lossily, so a stray byte does not drop the file or replace it with an encoding failure. Other read errors contribute no source text. `unanalyzableSql` still applies to SQL the statement pass cannot parse.
