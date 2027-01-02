# `postgres-catalog-counts`

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

When an advisory names an unresolved input, replace the named fragment with
literal SQL or branch between complete queries and bind data separately.
Use an imported tagged `const` only as a direct append to a fresh builder.
An alias or a mutation in another file can leave all uses unproven.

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

The rule counts objects in the live schema produced by migration replay. SQL
shape selectors count both standalone SQL files and statically recoverable SQL
embedded in configured TypeScript or JavaScript executor calls; unresolvable
embedded SQL follows the configured PostgreSQL unanalyzable-SQL policy.

For a fixed sequence of appends, use a single call such as
`for (const part of [' WHERE active', ' FOR UPDATE']) appendPart(q, part)`.
The helper can be local or imported. Use a direct array of up to 16 literals
and a `const` loop variable. A runtime list or a helper that saves the
statement for later use can leave the SQL unproven.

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
`shapes` defaults to an empty list. Each shape has a unique, nonempty `name`
and one selector. Top-level `include` and `exclude` globs default to empty
lists and narrow the source files scanned for SQL selectors; a shape's own
`exclude` regex instead filters reported object keys.

Use `sqlInclude` for standalone SQL inputs to SQL selectors. Configure the
standard PostgreSQL executor options below for embedded executor SQL. SQL shape
selectors need at least one of those inputs; configuring neither is invalid.
When standalone SQL is the only configured input and the rule filters select no
matching SQL files, the rule reports a configuration finding on `sqlInclude`.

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
| `sql-shape` with `shape` | Standalone statements and recoverable embedded executor statements with `AS MATERIALIZED` CTEs (`materialized`), lateral derived tables or function table factors (`lateral`), `UNION` set operations (`union`), `SELECT DISTINCT` or `DISTINCT ON` (`distinct`), or `WITH RECURSIVE` clauses (`recursive-cte`). |
| `sql-unanalyzable` | Unanalyzable statement occurrences from standalone SQL, including quoted SQL and PL/pgSQL routine bodies |

Set an explicit `sqlInclude` when either SQL selector should count standalone
SQL. The rule uses the prepared standalone SQL facts for matching paths.
`sql-shape` also uses the request's prepared embedded-SQL facts for recoverable
SQL in executor calls selected by the standard PostgreSQL options, including
`importSpecifier`, `executorNames`, `extraExecutorNames`,
`excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`,
`executorOptionProperties`, `executorOptions`, and `trustedSqlTags`. Its keys
contain the relative file path, the starting line, and an occurrence number;
embedded keys use the physical declaration path and line. Match that path in
shape exclusions. Alternatives at one statement start share an occurrence
number within each executor call. A shape present in any alternative counts
once. Unrecoverable arguments and SQL parse failures follow the configured `unanalyzableSql` policy: the default
`fail` reports a blocking `unanalyzable` finding, `ignore` skips it, and
`advise` records a non-failing advisory and SQL verdict when
`--include-sql-verdicts` is enabled. Trigger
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
Optional `exclude` regexes match the reported keys; for `sql-shape` and
`sql-unanalyzable` selectors, `exclude` matches only the `path:line#ordinal`
position and never the `@<short-hash>` suffix. Partition leaves omitted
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

### Statements that moved

`sql-shape` and `sql-unanalyzable` keys record the relative path, starting line,
occurrence number, and (in new findings) a 12-hex-character hash of the
statement's normalized text: `queries/report.sql:3#2@a1b2c3d4e5f6`. The key
printed in a finding is the exact key to paste into the baseline. A baseline may
mix hashed keys and legacy `queries/report.sql:3#2` keys without a hash.

Selectors are compared per file:

- A file whose count did not change is not listed, even when its keys differ or
  one statement replaced another. Its old baseline keys stay valid.
  This holds also when the count of another file rises.
- In a file without a key in the baseline, every statement is new and is listed
  under `added objects`.
- When every baseline entry in the file carries a hash and still matches a
  current statement (so no unhashed entry and no stale hash remain, such as
  after an earlier same-count edit), statements are matched first by
  `(position, hash)` and then by `hash` as a multiset. Statements that only
  moved inside the file are omitted, and the new appended, inserted, shifted,
  or duplicate statement is listed under `added objects` with its exact line
  and pasteable key.
- When a file still relies on unhashed baseline keys or has an unmatched
  baseline hash (for example, after an earlier edit that kept the count equal),
  the message reads `queries/insert.sql rose from 3 to 4 (not in the baseline:
  queries/insert.sql:7#4@<hash>; a new statement can also be at another line,
  usually just above)`. Compare the file with its last reviewed version to find
  the new statement.

A falling count lists `removed objects` when every current statement in the file
matches a hashed baseline entry, or the file has no statement left, and
otherwise lists the keys that are `only in the baseline`, with their old
positions (the condition "lacks a hash or no longer matches a current statement"
applies to rising counts only). A statement moved to another file is listed as
added there.

`no-mistakes` `0.118.0` reads baselines containing `@<short-hash>` keys with the
same pass or fail result, and lists every position of a rising file for such
keys.

To accept a rise with only `added objects`, paste those exact keys into the
baseline. When the message says that a file `rose from` one count to another,
replace that file's keys with its current ones: set the shape's array to `[]`
for one run, and the finding lists every current key. Keys of files that the
message does not name can stay, unless the next run reports that one of those
counts fell.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-catalog-counts` or
`-- no-mistakes-disable-next-line postgres-catalog-counts`. A file-level directive
suppresses findings anchored to that migration.

An increased count points to an added object's defining migration line when
available. For SQL statements it points to a key under `added objects`, or else to
the first key, in line order, that the baseline lacks in a file whose count rose
(which can be a moved statement when that file uses unhashed baseline keys). A
count change with no added object points to line 1 of the first migration. A
baseline shape that is no longer configured is reported at its line in the
baseline file. Use the reported line for a line directive. Prefer a targeted
`exclude` for a generated object family that should stay outside the count.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`.

## Related rules

- [PostgreSQL lock inventory](postgres-lock-inventory.md) compares a reviewed lock-site baseline.
- [PostgreSQL table shape](postgres-table-shape.md) checks required columns, keys, and triggers.
