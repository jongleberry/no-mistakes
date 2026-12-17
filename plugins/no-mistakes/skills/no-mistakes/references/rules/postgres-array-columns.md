# `postgres-array-columns`

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Flags a column whose `data_type` is an array. Array columns have no per-element
foreign key, index, or cascade. A reviewed `allow` entry keeps the few arrays
an external protocol defines. `uuid[]` is never allowlisted: each reference
belongs in a child row.

With `unanalyzable: error`, a conditional `COMMENT ON TABLE` or `COMMENT ON COLUMN`
alone does not require a catalog. Supply type evidence if the column inventory
or element type is unknown.

If `DROP TABLE IF EXISTS ... CASCADE` reports an unknown target after an
unresolved table or column comment, include the target's creation in
`postgresCatalog.sqlInclude` or supply a complete schema catalog. Strict
checks can now exit 1 because the drop may also remove dependent columns.

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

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
  - rule: postgres-array-columns
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      neverAllowElementTypes: ['uuid']
      allowElementTypes: []
      allowEnumElements: false
      allow:
        - object: 'column:oauth_clients.redirect_uris'
          reason: 'OAuth 2.0 client metadata (RFC 7591) defines this as a list'
```

With no allow options configured, the rule flags every array found in the
migration scope.

## Why and when

Use this rule when a snapshot should not grow `text[]` tag lists or `uuid[]`
reference lists. A child table or an enum keeps the values queryable. OAuth
scopes and similar protocol fields stay, with a reason on the allow entry.

## What it catches/requires

A column is an array when `data_type` ends with `[]`. The element type is that
string with every trailing `[]` removed, so `integer[][]` has element type
`integer` and `character varying[]` keeps the space. Migration replay
normalizes confirmed built-in array aliases such as `pg_catalog._uuid` to
bracket spellings such as `uuid[]`. Configure element types with scalar names
such as `uuid`. Comparison with the configured lists is case-insensitive.
Catalog enum matching is case-insensitive
for bare, unquoted element types. Qualified or quoted element types use
PostgreSQL identifier matching, including case-sensitive quoted names and the
enum's schema.

The column is skipped when the element type is in `allowElementTypes`, or when
`allowEnumElements` is set and the element type names a catalog enum.
An explicit array can still be checked when migration replay cannot resolve
its element type. If an enum exemption could apply, the rule warns and defers
that decision until the element type is resolved. A column bound to a domain
uses that binding for the enum exemption.
A confirmed catalog array alias keeps its built-in binding for this exemption,
even when an application schema contains a same-named enum.
When the migration inventory is complete, the rule still reports stale
allowances it can evaluate. It warns when an unresolved column type defers
an allowance audit.
An unqualified element type matches a schema-qualified enum. A qualified
element type matches only that full name, so `audit.report_types` is not the
enum `public.report_types`.
Otherwise it is reported. An element type in `neverAllowElementTypes` uses the
never-allowed text. An `allow` entry cannot suppress that finding. The entry
is reported as `allow entry <object> cannot excuse a <type>[] column` and is
not also reported stale.

## Options and defaults

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements). `neverAllowElementTypes` defaults to `["uuid"]`. `allowElementTypes` defaults to `[]`. A type that appears in both lists is a configuration error. `allowEnumElements` defaults to `false`. `allow` defaults to `[]`. An empty reason, a duplicate object, or an object ref that is not `column:<table>.<column>` is a configuration error.
For example, `table:orders` is invalid in this rule's `allow` list.

## Valid example

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "oauth_clients": {
      "columns": { "redirect_uris": { "dataType": "text[]" } }
    }
  }
}
```

With the allow entry in the config above, `redirect_uris` is not a finding.
`weekday[]` is not a finding when `allowEnumElements` is true and `weekday` is
a catalog enum. `smallint[]` is not a finding when `allowElementTypes`
includes `smallint`.

## Counterexample

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "tag_names": { "dataType": "text[]" },
        "coupon_ids": { "dataType": "uuid[]" }
      }
    }
  }
}
```

`tag_names` reports:

`column is an array (text[]); store the values as child rows or an enum, or add an allow entry with a reason`

`coupon_ids` reports:

`column is a uuid[] array; model each reference as a child row with a foreign key (uuid arrays cannot be allowlisted)`

An allow entry for `column:orders.coupon_ids` does not remove that finding. It
adds `allow entry column:orders.coupon_ids cannot excuse a uuid[] column`.

## Fix

Store the values as child rows, or as an enum when the set is closed. For a
protocol list that has to stay an array, add an `allow` entry with a reason.
Do not allowlist a `uuid[]` column; give each reference its own row and
foreign key.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. The rule reads the schema produced by migration replay.

### Unanalyzable inputs

When replay leaves facts unknown, the rule skips the checks that depend on them and reports a warning. A saved catalog or live connection can supply those facts.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-array-columns` or
`-- no-mistakes-disable-next-line postgres-array-columns`. A file-level directive
suppresses findings anchored to that migration.

Findings from a saved catalog or a live connection are reported at line 1, so
SQL comments cannot suppress those. Use `allow: [{object, reason}]` with object
ref `column:<table>.<column>` for those findings. An entry that matches no
finding is an `unused-allow-entry` diagnostic on its configuration entry. An
entry that names a never-allowed array is reported with the "cannot excuse"
text instead of an unused-entry diagnostic, and the column finding stays.

## Related rules

`postgres-finite-text-columns` catches a text column that a `CHECK` has
already pinned to a fixed set. `postgres-column-naming` checks the names of
the foreign-key columns that replace a `uuid[]`.

Unused exception reporting uses the shared `unused-allow-entry` diagnostic
and `reportUnusedAllowEntries` policy. An entry counts as used only when it
suppresses or justifies a finding in the checked input. Entries outside the
checked scope stay silent; uncertain or partial evidence cannot prove an entry
unused. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

## Committed routine drop

RESTRICT leaves the columns intact. A gap in routine inventory does not hide the array on line 2.

The saved migration uses the app-scoped check with `unanalyzable: ignore`.

```sql
CREATE SCHEMA app;
CREATE TABLE app.items (tags text[]);
DROP ROUTINE IF EXISTS app.retired(IN integer) RESTRICT;
```

Before #6353 (9577a3515)

```console
$ no-mistakes check --root test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/restrict-array --config check.yml --format json
postgres-array-columns skipped checks with incomplete migration evidence; supply --connection-env or schemaCatalogPath to resolve unknown facts
{"advisories":[],"codebase":[],"integration":[],"queues":[],"react":[],"rules":[],"warnings":["postgres-array-columns skipped checks with incomplete migration evidence; supply --connection-env or schemaCatalogPath to resolve unknown facts"]}
exit 0
```

After #6353

```console
$ no-mistakes check --root test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/restrict-array --config check.yml --format json
{"advisories":[],"codebase":[],"integration":[],"queues":[],"react":[],"rules":[{"file":"replay.sql","line":2,"message":"replay.sql: column:items.tags: column is an array (text[]); store the values as child rows or an enum, or add an allow entry with a reason","rule":"postgres-array-columns","target":"column:items.tags"}],"warnings":[]}
exit 1
```
