# `postgres-explicit-columns`

## Setup

`postgres-explicit-columns` and `postgres-required-predicates` also support
`low` for literal SQL and the bounded helper subset; unsupported or residual
inputs follow `unanalyzable`.

Applies to PostgreSQL files, configured TypeScript and JavaScript executors,
[configured Rust SQLx functions](../docs/configuration/rules.md#rust-sqlx-executors),
[configured Python executors](../docs/configuration/rules.md#python-psycopg-executors),
[configured C# Npgsql executors](../docs/configuration/rules.md#c-npgsql-executors),
and [configured Swift PostgresNIO executors](../docs/configuration/rules.md#swift-postgresnio-executors).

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

Require an explicit column list instead of `SELECT *` or `RETURNING *` when the
relation is wider than `maxColumns`, or when it is named in `relations`.

```yaml
rules:
  - rule: postgres-explicit-columns
    scope: repository
    options:
      include: ["src/**/*.ts", "queries/**/*.sql"]
      exclude: ["**/*.test.ts"]
      importSpecifier: "@example/db"
      sqlInclude: ["queries/**/*.sql"]
      schemaCatalogPath: db/schema.json
      maxColumns: 12
      relations: [orders, accounts]
      allowWholeRowFunctions: [row_to_json, to_json, to_jsonb, json_agg, jsonb_agg]
      checkReturning: true
      unanalyzableSql: ignore
```

For tables created by runtime SQL, declare the relation name pattern and its
template in
[`postgresCatalog.runtimeTables`](../postgres-source.md#runtime-generated-tables).
The rule uses the template's column count to check concrete names that match
the declaration.

## Why and when

`SELECT *` fetches every column, including large values the caller
never reads, and it blocks index-only scans. A column added later is also
returned to every star caller, which is how sensitive columns leak into API
responses. Enable this on application queries that should name the columns they
use. Views stay allowed unless you list them in `relations`, because a view's
column list is itself a reviewed contract.

## What it catches/requires

A standalone `TABLE accounts` reads every column of `accounts`, so it is
checked like `SELECT * FROM accounts` when that relation is configured.
The same check applies when `TABLE accounts` is an arm of a supported set
operation, such as `SELECT id FROM safe UNION ALL TABLE accounts`. This
also covers TABLE arms inside UPDATE and DELETE subqueries; an EXISTS arm
remains exempt from explicit-column stars. SQL fragment checks also inspect
subqueries nested in expressions such as `SUBSTRING`, `TRIM`, and `COLLATE`.

The rule reads star projections from the statement pass and column counts from
prepared schema facts. Configured migration SQL supplies migration-derived
facts; `schemaCatalogPath` or a live database can supplement unknown facts. It
reports a star when the table has more than
`maxColumns` columns, or when the relation is listed in `relations`.
`maxColumns: 0` reports every catalog table, whatever its width.

It does not report `EXISTS (SELECT *)`, `NOT EXISTS (SELECT *)`, `COUNT(*)`, a
star inside `allowWholeRowFunctions`. When the consuming query selects only
named columns from a CTE or derived table (including a `LATERAL` subquery),
the rule skips that inner projection's star. This also applies through chains
of non-recursive CTEs when every reference narrows the output. A whole-row use
such as `cte.*` or `(cte).*` keeps the source star subject to the catalog and `relations`
checks, even when another consumer selects named columns. A relation row projection
such as `(w).*` resolves column names across visible inner and outer
lateral/correlated scopes before falling back to table aliases (reporting
table-typed columns against their table, keeping non-table composite columns
clean, and preserving uncertainty when catalog coverage is incomplete).
Positional column aliases on a catalog table overlay the catalog's ordered
column names: `payload` in `envelopes AS e(envelope_id)` still has the type of
the second catalog column. A uniform-width `VALUES` subquery with aliases
covering that width supplies those aliases as fixed output names, and a bare
literal supplies PostgreSQL's `?column?` output name; unknown widths or
incomplete catalogs still preserve uncertainty.
Even when one column matches, another relation in the same scope could
expose that name. If its columns are unknown, the rule reports the statement
as unanalyzable. A static cast such as `(w::widgets).*` resolves against the cast
type, an explicit row constructor such as `(ROW(...)).*` or `(a, b).*` has
fixed width and keeps a sibling `UNION ALL` arm's stars visible to the rule,
and unrecognized `(expr).*` projections are reported as unanalyzable (`unknown-row-wildcard`)
rather than passed silently. A fixed-width
`UNION ALL` arm keeps forwarded stars visible to the rule. A `NATURAL JOIN`
uses whole rows from its operands, including inside a parenthesized join.
Other relations keep their own projection demand. Recursive WITH makes
every sibling alias local in each body. Non-recursive WITH makes an alias local
after its definition, so a same-named relation in the body resolves in the
enclosing scope. A nested declaration's consumers belong to that declaration.
Schema-qualified physical
relations remain checked. One finding is emitted per star and relation. `RETURNING *` uses the same rule when
`checkReturning` is true, including data-modifying CTEs. Bare RETURNING stars
expand the mutation target; qualified stars can also refer to UPDATE FROM or
DELETE USING tables. Schema-qualified relations retain their full catalog
identity, and table-valued functions are not catalog tables.

With no `relations` entries the rule still reports known tables wider than the
default `maxColumns` of 12. `schemaCatalogPath` or a live connection
(`check --connection-env <NAME>` or the Node API `connectionEnv`) supplies
catalog evidence; select migration
SQL with root `postgresCatalog.sqlInclude` or project PostgreSQL `sqlInclude`
(with neither a catalog nor a migration scope, omitting `schemaCatalogPath` is
a configuration error, exit 2). When required schema facts remain unavailable, see the shared
[schema supplement guide](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for the check's skip warning and the input that enables the work.

Every complete SQL alternative
of a branching executor call is checked. A choice between `SELECT id` and
`SELECT *` still reports the star path when its relation is covered; all
explicit-column paths pass without an unanalyzable finding. Recovery is capped
at 16 versions and preserves branch-fragment source locations for suppressions.
Opaque or over-cap calls retain `unanalyzableSql` behavior.

### Fragment-level checks on assembled statements

Even when an assembled statement cannot be recovered as one complete SQL string
(for example, under `unanalyzableSql: ignore`), the rule still inspects
individual SQL fragments for `*`, `alias.*`, and `RETURNING *`:

- **Appended builder fragments** — both `sql`-tagged fragments (such as
  `q.append(sql\` RETURNING *\`)`) and plain-string appends (such as
  `q.append(' SELECT records.* FROM records')`), plus the builder's own leading
  SQL prefix when a later append is opaque. When the builder prefix declares a
  target table or `WITH` CTE, appended fragments resolve against it. A
  non-recursive `WITH` CTE enters scope only after its body closes, so a
  physical-table star inside a split CTE body is still reported while reads of
  the CTE after the closing `)` remain hidden. The analyzer drops a prefix once
  it exceeds 4,096 bytes. An opaque interpolation that changes a relation name
  loses the original relation identity.
- **Interpolated table names** — untagged templates (including concatenated
  templates and plain-string builder appends) whose `FROM` relation comes from a
  closed union of string literals (inline unions, local type aliases, or
  `(typeof TABLE_LIST)[number]`). Interpolations inside `sql`-tagged templates
  from `sql-template-strings` are bound as SQL value placeholders. This
  includes nested tagged templates. Each union member is checked against the schema
  catalog: any base table exceeding `maxColumns` (or listed in `relations`) is
  reported, while catalog views not listed in `relations` remain allowed.
- **Shared SQL constants** — string constants such as
  `const RETURNING_ALL = 'RETURNING *'` concatenated, interpolated, or appended
  into multiple statements are traced to each statement that uses them.
- **Unresolved fragment relations** — when a fragment or template contains a
  star whose relation cannot be resolved (an open `string` table name, a
  parameter builder with no known target table, or a relation absent from both
  the schema catalog and visible CTEs), the rule emits a non-failing advisory
  in `advisories` rather than skipping it silently. Catalog views not listed in
  `relations` and CTEs remain allowed.
- **Split statements** — the pieces of one builder are also read joined, in order:
  - A star the whole statement narrows is not reported, for example a `LATERAL`
    derived table re-aliased to the base table's name whose outer query
    projects explicit columns.
  - A `WITH` CTE or derived alias declared in an earlier piece resolves. A CTE
    hides a name only for the pieces after the one that declares it, and only
    until the `)` that closes the derived table holding its `WITH`, or the `;`
    that ends its statement. A piece the extractor could not recover may hold
    either, so a CTE does not hide a name across one, nor across a raw-text interpolation. A qualified
    star (`x.*` for `FROM users x`) reads the table its alias binds to, so a
    derived alias that merely shares the table's name does not hide it.
  - An alias hides an outer name only where it is in scope. An inner `x.*` inside
    a derived table's own body still counts as the outer `x` returning the row.
  - Stars are matched between a piece and the joined statement by line and
    relation, with counts. `(SELECT * FROM users) u, (SELECT * FROM users) v`
    still reports one `users` star, on that line.
  - An `append` the analysis cannot recover (`q.append(columns)`,
    `q.append(...columns)`, one inside a callback or nested function, or a
    conditional or `||` argument with one unknown arm) may add columns, tables,
    aliases or a predicate on a LATERAL alias (`WHERE c IS NOT NULL` needs the
    whole row). Wherever it sits after the select list, including after the
    last recovered piece, nothing is narrowed and each piece's stars are
    reported on their own.
  - An unrecoverable `append` inside a select list (`q.append(columns)` between
    `SELECT o.id` and `FROM`) is an expression the caller adds, not a clause, so
    the visible SQL is still narrowed. A star it would narrow is reported as an
    unresolved-SQL advisory, not an error, because the hidden piece could still
    be `, u.*`. A star the visible SQL leaves wide stays an error.
  - A helper that receives the builder as a parameter and appends to it
    (`function appendFrom(q: SQLStatement) { q.append(...) }`) contributes its
    pieces in order. Each explicit `if`/`else` alternative includes the appends
    it shares with other arms. If the alternative limit is exceeded, the rule
    uses the per-append fallback and reports stars it can narrow as advisories.
    A visible whole-row read or a later opaque append on a compatible arm keeps
    the finding. When the caller's projection is unavailable, the rule assumes
    it lists explicit columns and supplies a left relation for an opening
    `JOIN`. A narrowed star in a
    `LATERAL` or derived table produces an advisory. A whole-row read such as
    `, c.*` keeps the finding for that alternative and for the same star in the report.
  - If an alternative fails to parse, the rule also tries each append alone
    behind the assumed projection. The fallback can narrow a star when the
    alternative has enough visible SQL and its other appends leave the row
    narrowed. Whole-row reads include `SELECT DISTINCT *`, `SELECT ALL *`,
    `SELECT DISTINCT ON (...) *`, `c.*`, a bare alias such as `"C" IS NOT NULL`,
    `ORDER BY c` or `to_jsonb(c)`, and a `NATURAL` join. An unqualified star in
    a subquery fully contained in another append reads that subquery's rows.
    A raw-text hole or an opaque append outside a select list prevents the
    fallback.
  - Raw SQL text interpolated into a piece (`` q.append(`, ${columns}`) ``,
    `q.append(", " + columns)`, `` `... ${filter}` `` inside one template) is
    unknown text and can change the projection, so any such hole anywhere in
    the joined text stops narrowing. A bound value in a `sql` tag
    (`` sql`... = ${id}` ``, sent as `$N`) is not raw text and does not.
  - A blank literal append (``q.append(sql``)``, `q.append("  ")`) adds no SQL
    and does not stop narrowing. Neither do `null`, a boolean, or the global
    `undefined`, inside or outside a loop; a local binding named `undefined` is
    an ordinary value and stops narrowing. `q += false` and `q += null` are not
    blank: `+=` appends their text (`false`, `null`), so they stop narrowing. So is `q += false && ""`, which appends `false`.
  - A `TABLESAMPLE` argument cannot see the other items of its own FROM clause
    (PostgreSQL does not make it LATERAL), so a name in it is the outer row.
  - When the consumer lives only in a fragment that cannot be parsed, the star is
    judged on its own.

## Options and defaults

`unanalyzableSql: advise` reports residual uncertainty in non-failing advisories.
`--include-sql-verdicts` adds [per-subcheck SQL verdicts](../docs/postgres-sql-verdicts.md).

`include`, `exclude`, `importSpecifier`, `executorNames`, and `unanalyzableSql`
match `postgres-required-predicates`. `unanalyzableSql` defaults to `fail`.

`sqlInclude` defaults to `[]`, so `.sql` files are not scanned until you set
globs. `schemaCatalogPath` has no default and optionally names a catalog
generated with [`no-mistakes postgres catalog`](../docs/cli/postgres.md); it
supplements migration facts. `maxColumns` defaults
to `12`; `0` means every catalog table. Values outside `0` through `4294967295` are configuration errors.
`relations` defaults to `[]`. An empty name or a duplicate name is a config
error. `allowWholeRowFunctions` defaults to `row_to_json`, `to_json`,
`to_jsonb`, `json_agg`, and `jsonb_agg` (matched case-insensitively). An empty
list means no function is exempt. An empty or duplicate name is a config error.
`checkReturning` defaults to `true`.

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

The rule recognizes `pg_class` and `pg_inherits`, including their
`pg_catalog`-qualified names.

## Valid example

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "id": {
          "dataType": "uuid"
        },
        "status": {
          "dataType": "text"
        },
        "account_id": {
          "dataType": "uuid"
        }
      }
    },
    "tags": {
      "columns": {
        "id": {
          "dataType": "uuid"
        },
        "name": {
          "dataType": "text"
        },
        "slug": {
          "dataType": "text"
        }
      }
    },
    "accounts": {
      "columns": {
        "id": {
          "dataType": "uuid"
        },
        "name": {
          "dataType": "text"
        }
      }
    }
  },
  "views": {
    "orders_summary": {
      "columns": {
        "id": {
          "dataType": "uuid"
        }
      }
    },
    "audit_view": {
      "columns": {
        "id": {
          "dataType": "uuid"
        }
      }
    }
  }
}
```

```sql
-- queries/examples.sql
SELECT id, status FROM orders WHERE id = $1;
SELECT * FROM tags;
SELECT EXISTS (SELECT * FROM orders WHERE account_id = $1);
SELECT COUNT(*) FROM orders;
SELECT row_to_json(o.*) FROM orders o WHERE id = $1;
WITH r AS (SELECT id, status FROM orders) SELECT * FROM r;
```

`tags` has three columns, under the default limit of 12. `orders` is listed
in `relations`, so the explicit list and the `row_to_json` wrapper pass even
though its catalog lists only three columns.

Assembled statements and closed-union templates that read only views, CTEs, or
explicit columns also pass:

```ts
// src/examples.ts
import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

type ViewTarget = "orders_summary" | "audit_view";

export function loadFromView(table: ViewTarget, id: string) {
  return query(`SELECT * FROM ${table} WHERE id = $1`, [id]);
}

export function loadFromCte(id: string, filter?: SQLStatement) {
  const q = sql`WITH inserted AS (INSERT INTO orders (id) VALUES (${id}) RETURNING id)`;
  if (filter) q.append(filter);
  q.append(" SELECT inserted.* FROM inserted");
  return query(q);
}
```

## Counterexample

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "id": {
          "dataType": "uuid"
        },
        "status": {
          "dataType": "text"
        },
        "account_id": {
          "dataType": "uuid"
        }
      }
    },
    "tags": {
      "columns": {
        "id": {
          "dataType": "uuid"
        },
        "name": {
          "dataType": "text"
        },
        "slug": {
          "dataType": "text"
        }
      }
    },
    "accounts": {
      "columns": {
        "id": {
          "dataType": "uuid"
        },
        "name": {
          "dataType": "text"
        }
      }
    }
  },
  "views": {
    "orders_summary": {
      "columns": {
        "id": {
          "dataType": "uuid"
        }
      }
    },
    "audit_view": {
      "columns": {
        "id": {
          "dataType": "uuid"
        }
      }
    }
  }
}
```

```sql
-- queries/examples.sql
SELECT * FROM orders WHERE id = $1;
SELECT o.*, a.name FROM orders o JOIN accounts a ON a.id = o.account_id;
UPDATE orders SET status = 'paid' WHERE id = $1 RETURNING *;
WITH recent AS (SELECT * FROM orders WHERE id > $1) SELECT id FROM recent;
```

`orders` is listed in `relations`. The join reports `orders`. It also reports `accounts`
when that name is in `relations` and the query stars it. The CTE example
selects only `id` and passes.

Assembled builders, closed-union table interpolations containing a base table,
and shared `RETURNING *` constants are also reported (even under
`unanalyzableSql: ignore`), and unresolvable fragment relations emit advisories:

```ts
// src/examples.ts
import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

const RETURNING_ALL = "RETURNING *";
type MixedTarget = "orders" | "orders_summary";

export function archiveOrder(id: string, filter?: SQLStatement) {
  const q = sql`UPDATE orders SET status = 'archived' WHERE id = ${id}`;
  if (filter) q.append(filter);
  q.append(sql` RETURNING *`); // reported against orders
  return query(q);
}

export function loadMixed(table: MixedTarget, id: string) {
  return query(`SELECT * FROM ${table} WHERE id = $1`, [id]); // reported against orders
}

export function deleteOrder(id: string) {
  return query(`DELETE FROM orders WHERE id = $1 ${RETURNING_ALL}`, [id]); // reported against orders
}

export function appendUnknown(q: SQLStatement) {
  q.append(sql` RETURNING *`); // reported as an unresolved advisory
}
```

When a local or directly imported helper returns a static SQL template, a
finding points to the star in that helper's source file and literal. Assignment
to a local variable and static `.append()` fragments retain the file and line
of each original literal, including separate stars in a composed query. An
imported SQL tag such as `sql-template-strings` is supported inside these
helpers. The caller must be included in the check; an unused exported helper
does not create a finding. Imported helper recovery follows the shared rules in
PostgreSQL fact sources:
relative, `tsconfig` `paths` and barrel imports, and calls whose arguments are
all string literals. Non-literal arguments, unresolved or ambiguous imports,
and computed helper calls remain unanalyzable.

## Fix

List the columns the caller uses:

```sql
SELECT id, status FROM orders WHERE id = $1;
```

For a whole-row JSON payload, keep the star inside a function listed in
`allowWholeRowFunctions`, such as `row_to_json(o.*)`.

For assembled builders, interpolated tables, and shared constants, replace `*`
and `RETURNING *` with an explicit column list (or restrict interpolated table
unions to catalog views not listed in `relations`):

```ts
const RETURNING_COLUMNS = "RETURNING id, status";
q.append(sql` RETURNING id, status`);
```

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
alternatives, and use fresh configured builders. Findings retain the physical SQL
locations. SQL files selected by `sqlInclude` keep their existing behavior at both
efforts.

Low does not infer SQL through a namespace-member value: `query(queries.list)`
remains unanalyzable even when `queries.list` is a literal constant. Pass a direct
literal or a local `const` initialized to a literal, or use `effort: max` for
namespace-constant inference. A namespace-member executor such as
`db.query('SELECT id FROM orders')` remains eligible when configured; this limit
applies to the SQL value, not the executor binding.

For example, low checks each call below, including the known star in the bounded
helper:

```ts
import { query } from '@example/db';

const sql = `SELECT * FROM orders`;
query('SELECT * FROM accounts');
query(sql);

function load() {
  return query(`SELECT * FROM tags`);
}
```

Use `effort: max` to analyze shapes outside the bounded low subset. The default
remains `max`.

### Unanalyzable inputs

Inputs this rule cannot prove are never treated as clean; they follow `options.unanalyzable`.

- At either effort, SQL that fails to parse follows `options.unanalyzable`; successfully parsed sibling statements remain checked. At low, executor calls also follow this policy when their SQL is dynamic or outside the supported literal, one-const, configured-template, or bounded helper shapes. This includes unresolved or ambiguous helpers, unsupported mutations or aliases, and exhausted helper/alternative/work/size bounds. Max retains its existing behavior for these inputs, including the 16-alternative cap. Selected `.sql` files retain their existing parse-failure behavior at both efforts. Inputs the rule cannot prove are never treated as clean:
  - `report` (default): fails as a finding, e.g. `executed SQL is not statically recoverable for explicit columns; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore` or `SQL could not be analyzed for explicit columns`.
  - `advise`: a non-failing advisory with the same reason.
  - `ignore`: omitted.

  Definite violations remain findings under every policy, including `ignore`; a known star found on one helper path is not hidden by an uncertain sibling path. The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore` keep their names. Low may report uncertainty that max resolves, so compare definite findings separately from residual diagnostics.

Native SQL parse failures selected by this rule remain visible as non-failing
advisories under `unanalyzableSql: advise`, including when no executor calls
are selected. Valid sibling statements still receive ordinary rule findings.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Use `-- no-mistakes-disable-next-line postgres-explicit-columns` in SQL
or `// no-mistakes-disable-next-line postgres-explicit-columns` in TypeScript.
Outside query templates, use the same syntax for `no-mistakes-disable-line` on the finding
or `no-mistakes-disable-file` at the start of the file. Findings point to each star projection, and
embedded SQL parse failures point to their host call or declaration, so line
suppression applies at the affected query. For a recovered imported helper,
line suppression at the original SQL literal applies to that finding.

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

Unused disable comments advise by default at the comment line, including when
a finding moves to a different statement line. Unknown or disabled rule IDs
are reported separately. Remove a stale exception or move a justified one to
the finding's actual location. Repository
`reportUnusedDisableDirectives: report | advise | ignore` controls this audit;
see [suppression hygiene](../docs/configuration/suppressions.md).

## Related rules

`postgres-required-predicates` requires predicates on named columns.
`postgres-sql-shape-policy` bans selected query shapes. This rule only cares
about star projections and `RETURNING *`.

## Invalid UTF-8

Source text this rule reads, including standalone SQL, is decoded lossily, so a stray byte does not drop the file or replace it with an encoding failure. Other read errors contribute no source text. `unanalyzableSql` still applies to SQL the statement pass cannot parse.

## Migrations that declare no table

`SELECT * and RETURNING * widths were not checked: replaying the migrations ... proves no table` is one finding
for the whole rule, on the rule's config entry. It appears when a `*` expands a table,
but neither the replayed migrations nor a selected file declares a table (a
temporary table does not count). Check that `postgresCatalog.sqlInclude` (or
the project's `postgres.sqlInclude`) matches the migrations that create the
tables, that those `CREATE TABLE` statements are unconditional, and that
`postgresCatalog.schema` names their schema. Otherwise set `schemaCatalogPath`.
A relation listed in `relations` is reported without any table, so it needs none.

Suppress it with a `# no-mistakes-disable-next-line postgres-explicit-columns: reason`
comment above the rule entry. A project with no migration setting, or a saved
catalog, never gets this finding.
