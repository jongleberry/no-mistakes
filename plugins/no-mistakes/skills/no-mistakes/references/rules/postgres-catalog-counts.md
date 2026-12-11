# `postgres-catalog-counts`

## Why and when

Use a checked-in baseline to review changes in catalog counts. Configure which
shapes to count. Keep the baseline under the ownership policy for schema changes.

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
  - rule: postgres-catalog-counts
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      baselineFile: db/catalog-counts.json
      shapes:
        - name: leaseTables
          select: {kind: table-columns, columns: [lease_token, lease_expires_at]}
        - name: cursorTables
          select: {kind: table-name, pattern: '_cursors$'}
          exclude: ['^generated_']
```

## What it catches

The rule counts objects in the live schema produced by migration replay.

## Valid example

The baseline JSON
maps shape names to arrays of unique object keys. A shape absent from the
baseline has a count of zero. If a key remains for a shape you removed or
renamed, restore the configured shape or have the baseline owners review
removing its entry.

```jsonc
// db/catalog-counts.json
{
  "leaseTables": ["notification_jobs"],
  "cursorTables": ["search_cursors"]
}
```

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "notification_jobs": {
      "columns": {
        "lease_token": { "dataType": "uuid" },
        "lease_expires_at": { "dataType": "timestamp with time zone" }
      }
    },
    "search_cursors": { "columns": { "id": { "dataType": "uuid" } } }
  }
}
```

## Options and defaults

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

`baselineFile` is required.
`shapes` and `exclude` default
to empty lists. Each shape has a unique, nonempty `name` and one selector.
Use rule-level `sqlInclude` for SQL selectors. If the rule filters select
no matching SQL files, the rule reports a configuration finding on `sqlInclude`.

| Selector | Keys counted |
| --- | --- |
| `tables` | Logical table names |
| `table-columns` with `columns` | Tables that contain every listed column |
| `table-name` with regex `pattern` | Tables whose decoded names match the regex |
| `column-name` with regex `pattern` | Columns whose unqualified names match the regex |
| `triggers` | Table trigger names |
| `indexes` | Table index names |
| `table-index-count` with integer `above` | Tables with strictly more indexes than the threshold |

Additional selectors use parsed query and trigger-body facts.

| Selector | Keys counted |
| --- | --- |
| `trigger-cross-table-write` | Attached trigger functions with a direct insert, update, or delete of a relation other than the triggering table, including writes to a `MERGE` target |
| `trigger-row-lock` | Attached trigger functions with a parsed row-locking query |
| `sql-shape` with `shape` | Statements with `AS MATERIALIZED` CTEs (`materialized`), lateral derived tables or function table factors (`lateral`), `UNION` set operations (`union`), `SELECT DISTINCT` or `DISTINCT ON` (`distinct`), or `WITH RECURSIVE` clauses (`recursive-cte`). |
| `sql-unanalyzable` | Unanalyzable statement occurrences from standalone SQL, including quoted SQL and PL/pgSQL routine bodies |

Set an explicit `sqlInclude` for either SQL selector. The rule uses the
prepared standalone SQL facts for matching paths. Its keys contain the
relative file path, the starting line, and an occurrence number. Trigger
selectors use catalog function keys and count a body once across multiple
trigger attachments. The PostgreSQL parser identifies direct SQL in each
function body. Dynamic SQL and calls through other functions fall outside
the direct trigger-body selectors. If migration replay cannot resolve an
attached function and the selector does not exclude it, the rule warns and
defers that selector's entire baseline comparison. Include the function
declaration in the applicable `postgresCatalog.sqlInclude` and omit
`postgresCatalog.schema` if it filters out the function's schema. Counts omit
body behavior that cannot be recovered from unavailable bodies, unsupported
languages, or SQL that fails to parse.

Table-scoped members use keys such as `notification_jobs.lease_token`.
Optional `exclude` regexes match the reported keys. Partition leaves omitted
from the catalog's logical table projection do not count separately.

## Counterexample and fix

If a migration adds another lease table, the rule reports the increased count
and the added object keys. Consolidate or remove the new object, or have the
baseline owners review the increase. If the count decreases, replace the
shape’s baseline array with the current matching object keys, including any
new keys that replaced old ones. An equal count passes, including same-count
replacements.

This baseline has no cursor tables, but the catalog contains `search_cursors`.

```jsonc
// db/catalog-counts.json
{}
```

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "search_cursors": { "columns": { "id": { "dataType": "uuid" } } }
  }
}
```

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-catalog-counts` or
`-- no-mistakes-disable-next-line postgres-catalog-counts`. A file-level directive
suppresses findings anchored to that migration.

An increased count points to an added object's defining migration line when
available. A count change with no added object points to line 1 of the first
migration. Use the reported line for a line directive. Prefer a targeted `exclude` for a
generated object family that should stay outside the count.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`.

## Related rules

- [PostgreSQL lock inventory](postgres-lock-inventory.md) compares a reviewed lock-site baseline.
- [PostgreSQL table shape](postgres-table-shape.md) checks required columns, keys, and triggers.
