# `postgres-required-comments`

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

A table, column, view, or materialized view is reported when its schema
comment is missing or shorter than `minLength`.

For `objects: [table]`, a missing `LIKE` source alone leaves the destination
table comment check usable. For `objects: [column]`, resolve missing columns
and uncertain column comments. Ordering snapshots cannot prove comment text.
A complete catalog can supply an uncertain comment or a missing column.
An explicit SQL comment or removal on a known column survives an inventory
fill. Refresh stale catalog rows when they disagree with replay.
If a branch reuses a dropped or renamed column name, supply a catalog or repeat the
comment after the branch to document the column that now owns the name.

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

With only the migration scope configured, the rule checks tables and partitioned tables
and ignores columns and views.

Add this scope for the migration-backed check.

```yaml
postgresCatalog:
  schema: public
  sqlInclude: ['db/migrations/**/*.sql']
```

The examples below use a saved catalog as their schema input. When using a
migration scope, omit the example's `schemaCatalogPath` unless you need to
supplement unknown facts.

```yaml
rules:
  - rule: postgres-required-comments
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      objects: [table, view, materialized-view, column]
      columnNamePatterns: []
      exemptColumnNamePatterns: ["^(id|created_at|updated_at)$", "^vendor_"]
      minLength: 10
```

## Why and when

A schema comment is the documentation that travels with the database. It shows
up in psql, in generated types, and in AI tooling. Without a check, new tables
and views land with no `COMMENT ON`.

## What it catches/requires

The rule reads comments applied by the migrations. A comment is missing when it
is absent or when its trimmed length is below `minLength`. Whitespace alone
counts as missing. `table` includes partitioned tables, and a column comment
recorded on the partitioned parent counts.

- `table:<name>`: `table has no COMMENT ON TABLE`, or
  `table comment is shorter than <minLength> characters`. The finding also
  says to add `COMMENT ON` with at least `minLength` characters.
- `column:<table>.<column>`: `column has no COMMENT ON COLUMN`, or
  `column comment is shorter than <minLength> characters`.
- `view:<name>`: `view has no COMMENT ON VIEW`, or
  `view comment is shorter than <minLength> characters`.
- `materialized-view:<name>`: `materialized view has no COMMENT ON MATERIALIZED VIEW`,
  or `materialized view comment is shorter than <minLength> characters`.

When `column` is selected, an empty `columnNamePatterns` list checks every
column. Otherwise a column is checked only when its name matches one pattern.
`exemptColumnNamePatterns` is applied after that and skips the column even
when a pattern selected it.

Migration replay defers a selected column's missing-comment check and warns
when both the column type and comment evidence are unresolved. A recorded
comment, an explicit comment removal, or a compatible catalog observation
provides comment evidence.

## Options and defaults

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements). `objects` defaults to `[table]`. An empty
list, an unknown value, or a duplicate value is a configuration error.
`columnNamePatterns` and `exemptColumnNamePatterns` default to `[]`. An
invalid regex is a configuration error. `minLength` defaults to `1` and must
be at least 1. `allow` defaults to `[]`. `include`, `exclude`, and `projects`
select the migration paths where findings can appear. They also select the
saved catalog path itself: an excluded `schemaCatalogPath` is not loaded, so
without a migration scope a filter such as `include: ['db/migrations/**']`
with a catalog at `db/schema.json` yields no findings. See
[catalog path filters](../docs/postgres-facts/generated-schema-catalogs.md).

## Valid example

`COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment'`.
The same snapshot also documents `orders.display_name`, a regular view, and a
materialized view.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "comment": "One row per checkout; immutable after payment",
      "columns": {
        "display_name": {
          "dataType": "text",
          "comment": "Customer visible display name"
        }
      }
    }
  },
  "views": {
    "active_orders": {
      "definition": "SELECT id FROM orders WHERE active",
      "comment": "Orders that can still be changed"
    },
    "daily_order_totals": {
      "materialized": true,
      "definition": "SELECT count(*) FROM orders",
      "comment": "Daily count of all orders"
    }
  }
}
```

## Counterexample

`orders` has no comment. The other three independent examples omit a selected
column, view, or materialized-view comment while keeping unrelated objects
commented.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": { "id": { "dataType": "uuid" } }
    }
  }
}
```

`orders.display_name` has no column comment.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "comment": "One row per checkout; immutable after payment",
      "columns": {
        "id": { "dataType": "uuid" },
        "display_name": { "dataType": "text" }
      }
    }
  }
}
```

`active_orders` has no view comment.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "comment": "One row per checkout; immutable after payment",
      "columns": { "id": { "dataType": "uuid" } }
    }
  },
  "views": {
    "active_orders": { "definition": "SELECT id FROM orders" }
  }
}
```

`daily_order_totals` has no materialized-view comment.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "comment": "One row per checkout; immutable after payment",
      "columns": { "id": { "dataType": "uuid" } }
    }
  },
  "views": {
    "daily_order_totals": {
      "materialized": true,
      "definition": "SELECT count(*) FROM orders"
    }
  }
}
```

## Fix

Add `COMMENT ON TABLE`, `COMMENT ON COLUMN`, `COMMENT ON VIEW`, or
`COMMENT ON MATERIALIZED VIEW` with a trimmed length of at least `minLength`.
Exempt mechanical column names with `exemptColumnNamePatterns` instead of
writing filler comments.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. The rule reads the schema produced by migration replay.

### Unanalyzable inputs

When replay leaves facts unknown, the rule skips the checks that depend on them and reports a warning. A saved catalog or live connection can supply those facts.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-required-comments` or
`-- no-mistakes-disable-next-line postgres-required-comments`. A file-level directive
suppresses findings anchored to that migration.

For an intentional exception, add an entry under the rule's `options.allow`:

```yaml
allow:
  - object: table:schema_migrations
    reason: Owned by the migration runner
```

Snapshot JSON cannot carry `no-mistakes-disable` comments. Suppress an object
with `allow: [{object, reason}]`. `object` is `table:<name>`,
`column:<table>.<column>`, `view:<name>`, or `materialized-view:<name>`, and
`reason` is non-empty. An entry that matches nothing is reported as a stale
allow entry. An empty reason, an invalid object ref, or a duplicate object
fails configuration.

## Related rules

`postgres-column-requires-trigger`, `postgres-conflict-ordering`, and
`postgres-lock-ordering` read the same schema catalog. This rule reads table,
column, and view comments from that catalog.

Table names in `table:` and `column:` entries use PostgreSQL identifier
identity. For example, `column:"orders".secret` matches the same catalog object
as `column:orders.secret`. Use the exact catalog spelling for the column.

Unused exception reporting uses the shared `unused-allow-entry` diagnostic
and `reportUnusedAllowEntries` policy. An entry counts as used only when it
suppresses or justifies a finding in the checked input. Entries outside the
checked scope stay silent; uncertain or partial evidence cannot prove an entry
unused. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

When `reportUnusedAllowEntries` is enabled, `exemptColumnNamePatterns` entries are audited as
exceptions. A pattern is used only when it suppresses a finding after the rule's
positive selectors and column eligibility checks. Matching a compliant object
alone leaves the entry stale. Every overlapping pattern that suppresses the same
finding counts as used. Remove stale patterns to keep exceptions tied to current
policy violations. Stale entries use the shared `unused-allow-entry` diagnostic
and point to the configuration entry; only a successfully checked complete
catalog can establish that an entry is stale. An excluded, unreadable, malformed,
or partial catalog cannot establish staleness.

Column exemption auditing requires `objects` to include `column`. When column
checks are disabled, their exemptions are not audited. `columnNamePatterns`
defines the positive column domain: an exemption matching only columns outside
that domain suppresses no finding and is stale after a complete catalog check.
