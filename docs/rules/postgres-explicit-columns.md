# `postgres-explicit-columns`

Embedded SQL is supported in JavaScript and TypeScript. At maximum effort,
configured drivers also support Rust, Python, C# and Swift.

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

A view that uses `count(*) FILTER (WHERE active)` can share a migration
with `public.events(id, active)`. Once replay proves the view output,
the rule can check the base table even when the query never reads the view.
With `maxColumns: 0`, `SELECT * FROM public.events` produces a finding
and `SELECT id FROM public.events` passes.

It does not report `EXISTS (SELECT *)`, `NOT EXISTS (SELECT *)`, `COUNT(*)`, a
star inside `allowWholeRowFunctions`. When the consuming query selects only
named columns from a CTE or derived table (including a `LATERAL` subquery),
the rule skips that inner projection's star. This also applies through chains
of non-recursive CTEs when every reference narrows the output. A whole-row use
such as `cte.*` or `(cte).*` keeps the source star subject to the catalog and `relations`
checks, even when another consumer selects named columns. A relation row projection
such as `(w).*` resolves column names across visible inner and outer
lateral/correlated scopes before falling back to table aliases (so a composite
column sharing an alias name does not produce a false whole-table finding, a
column typed as a catalog table reports that table, and incomplete catalog
coverage preserves uncertainty). Positional column aliases on a catalog table
overlay the catalog's ordered column names: `payload` in
`envelopes AS e(envelope_id)` still has the type of the second catalog column.
A uniform-width `VALUES` subquery with aliases covering that width supplies
those aliases as fixed output names, and a bare literal supplies PostgreSQL's
`?column?` output name; unknown widths or incomplete catalogs still preserve
uncertainty.
Even when one column matches, another relation in the same scope could
expose that name. If its columns are unknown, the rule reports the statement
as unanalyzable. A static custom cast such as
`(w::widgets).*` resolves to the cast relation when known, whereas an explicit
row constructor such as `(ROW(...)).*` or `(a, b).*` has fixed width and keeps a
sibling `UNION ALL` arm's stars visible to the rule; other parenthesized row
expressions whose columns cannot be proven are reported as unanalyzable rather
than passed silently. A fixed-width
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
default `maxColumns` of 12. Select migration SQL with
`postgresCatalog.sqlInclude` or project PostgreSQL `sqlInclude` to establish
column inventories. A saved `schemaCatalogPath` or a live connection can
supplement unknown facts. If required column evidence is unavailable, the rule
skips with a warning.
[Optional schema supplements](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)

Every complete [SQL alternative](../postgres-facts.md#finite-sql-alternatives)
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

When migrations are configured but prove no table, and no selected file declares
one, the rule reports once that SELECT * and RETURNING * widths were not checked. A wrong folder name
would otherwise give a run that looks clean and checked nothing against a table.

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
[PostgreSQL fact sources](../postgres-facts.md#imported-and-literal-identifier-helpers):
relative, `tsconfig` `paths` and barrel imports, and calls whose arguments are
all string literals. Non-literal arguments, unresolved or ambiguous imports,
and computed helper calls remain unanalyzable.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-explicit-columns.md).
