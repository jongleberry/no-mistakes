# `postgres-key-column-types`

## Setup

To enforce primary-key and foreign-key column types, configure the
`postgres-key-column-types` rule with a nonempty `allowedTypes` list and supply
live evidence (`--connection-env` / `connectionEnv`) or `schemaCatalogPath`. Add
`allowEnumTypes: true` only when enum keys are intentional. Exceptions use
reasoned allow entries for the exact `constraint:<table>.<constraint>` target;
stale targets are reported.

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Checks primary-key and foreign-key referencing columns against an explicit list
of PostgreSQL types from migration replay. Stable identifiers keep
joins and references compatible when descriptive text changes. Foreign keys are
checked on the referencing side; the referenced table's own primary key is
checked by the primary-key rule. A referenced unique constraint does not get a
separate finding, and standalone unique constraints are not checked.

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
  - rule: postgres-key-column-types
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      allowedTypes: [uuid, bigint, integer, smallint]
      allowEnumTypes: true
      checkPrimaryKeys: true
      checkForeignKeys: true
      allow: []
```

## Why and when

Use this rule when identifiers should use stable, compact types such as UUIDs or
integers. Natural text keys can remain unique alternate keys, while foreign keys
refer to the stable primary key. Enum keys are opt-in and useful when the enum
definition itself is the intended identifier domain.

## What it catches/requires

The rule emits one finding per failing primary-key or foreign-key constraint and
lists invalid columns in the constraint's declared order. Type names compare
case-insensitively to `allowedTypes`, using the catalog's exact `data_type`.
For a confirmed built-in array alias in a migration, configure its authored
spelling, such as `pg_catalog._int4`. Domains keep their own type names and do
not inherit the type of their base. An `allowedTypes` entry that names an enum
also matches a non-array column when the catalog proves both spellings are the
same enum; domain columns never use this enum identity matching.
`character varying(32)` is
displayed as `character varying` in messages, but type matching retains the
catalog value. With `allowEnumTypes: true`, catalog enum types are allowed.

Partitioned parent relations are checked. Generated catalogs omit ordinary
partition leaves that have only inherited constraint clones, and retain a leaf
when it has its own primary or foreign key. Nested partitioned parents are also
checked. A handwritten formatVersion 2 snapshot's explicit key facts on a leaf
are checked as that leaf's own constraints; omit inherited clones to avoid
duplicate findings. `partitionOf` records the immediate parent, including its
schema when the parent is outside the catalog's schema.
Migration-backed checks skip a copied primary or foreign key on an ordinary leaf when an
ancestor in the selected schema supplies the key and its column types. This applies even
across intermediate partitions in other schemas. The leaf keeps local keys
and inherited keys with no visible source. For a composite key, each
column is checked on the leaf only if no visible ancestor can check it.
Unresolved column types still produce a warning. Remove stale
leaf-clone `allow` entries when the finding moves to the parent. If the
exception still applies, target the parent constraint with a reason.
An independently declared foreign key remains eligible when migration replay
cannot determine the parent primary index name, even on nested leaves.
Omit inherited foreign keys on ordinary leaves in supplemental catalogs.
Supply a catalog to resolve
the remaining primary index evidence if needed.

## Options and defaults

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies unknown facts. With no migration scope, a complete saved
catalog or live connection can supply the schema.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

- `allowedTypes` is required and must contain at least one distinct type name.
- `allowEnumTypes` defaults to `false`.
- `checkPrimaryKeys` and `checkForeignKeys` both default to `true`. At least one
  must stay enabled.
- `allow` defaults to `[]` and accepts `constraint:<table>.<constraint>` entries
  with a reason.

## Valid example

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {"id": {"dataType": "uuid"}},
      "primaryKey": {"columns": ["id"]},
      "indexes": {"orders_pkey": {"primary": true}}
    }
  }
}
```

## Counterexample

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {"id": {"dataType": "text"}},
      "primaryKey": {"columns": ["id"]},
      "indexes": {"orders_pkey": {"primary": true}}
    }
  }
}
```

With `allowedTypes: [uuid]`, this reports:

`schema.json: constraint:orders.orders_pkey: primary key uses text column id; use one of uuid, and keep any natural key as a separate unique constraint`

## Fix

Use an allowed stable key type, then keep a natural text identifier as a
separate unique constraint. For foreign keys, reference that stable key instead
of the natural text column.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. The rule reads the schema produced by migration replay.

### Unanalyzable inputs

When replay leaves facts unknown, the rule skips the checks that depend on them and reports a warning. A saved catalog or live connection can supply those facts.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-key-column-types` or
`-- no-mistakes-disable-next-line postgres-key-column-types`. A file-level directive
suppresses findings anchored to that migration.

Add an allow entry for the constraint identity (the table part matches by normalized identity, so quoted and unquoted spellings of the same table are one entry) and provide a reason. A
renamed or removed constraint makes the entry stale and reports it.

## Related rules

[`postgres-fk-index`](postgres-fk-index.md) checks whether foreign keys have
supporting indexes. [`postgres-array-columns`](postgres-array-columns.md) checks
array-valued columns.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. When a checked primary or foreign key has an unresolved column type, the
rule warns and defers the allowance audit for that constraint. With a complete
inventory, an unrelated type gap does not protect a stale allowance.
For other in-scope constraints, every allow
entry that did not suppress an emitted finding is a failing stale diagnostic
on that catalog file, including an entry for a key kind whose check is turned
off. A catalog outside `include` / `exclude` stays silent. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).
