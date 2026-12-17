# `postgres-relational-storage`

<!-- cspell:ignore citext -->

## Setup

Use `postgres-relational-storage` with live evidence or a catalog path to flag
unknown column types, `uuid[]` columns, UUID or encoded-id columns without a
foreign key, and `json` / `jsonb` columns that have not been reviewed.
Exceptions need an exact `column:<table>.<column>` object and a reason.

## Why and when

Flag columns that store relationships outside a foreign key. A complete schema
catalog reports an unknown column type, a `uuid[]` column, a UUID or encoded-id
column with no foreign key, a `json` or `jsonb` column that has not been
reviewed, and an exception that no longer names a column the rule would report.

This rule reads schema facts prepared from configured migration SQL and an
optional saved catalog or live database supplement. Product-specific types and
reviewed exceptions are parameters. The rule is off until configured. See the
[schema supplement guide](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for input selection and skip behavior.

## Options and defaults

Add this scope for the migration-backed check.

```yaml
postgresCatalog:
  schema: public
  sqlInclude: ['db/migrations/**/*.sql']
```

The examples below use a saved catalog as their schema input. When using a
migration scope, omit the example's `schemaCatalogPath` unless you need to
supplement unknown facts. If the rule warns about an unresolved migration
column type, include its declaration in `postgresCatalog.sqlInclude` or supply a
compatible catalog. Type-dependent policy and alias checks wait for that
evidence. A proven primary key
cannot use an `aliases` or `opaqueIds` exception, so those entries can still be
stale. An `opaqueJson` exception waits for the column type.

```yaml
rules:
  - rule: postgres-relational-storage
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      allowedTypes:
        - type: citext
          reason: case-insensitive text from the citext extension
      encodedIdTypes:
        - type: user_id
          reason: prefixed user identifiers stored as text
      aliases:
        - object: column:orders.parent_id
          reason: check keeps the column equal to the primary key
      opaqueIds:
        - object: column:orders.token
          reason: opaque session token, not a row reference
      opaqueJson:
        - object: column:orders.note
          reason: reviewed provider payload
```

- `schemaCatalogPath` optionally supplies unknown facts from a complete catalog.
  With no migration scope, a complete catalog can still supply the schema.
  Projects can inherit the path from their PostgreSQL configuration.
- `allowedTypes` (optional, default `[]`): `{ type, reason }` entries. `type` is
  a nonempty scalar (not an array) such as an extension type or a domain.
  `reason` is nonempty. Duplicate names are compared after normalization
  (`CIText` and `citext` collide). These entries are not stale-checked.
- `encodedIdTypes` (optional, default `[]`): the same shape as `allowedTypes`.
  A scalar column of one of these types is an identifier and needs a foreign
  key, the same way `uuid` does. The same type may appear in both lists;
  encoded-id semantics win, so listing `jsonb` here makes it an identifier
  instead of a JSON review. These entries are not stale-checked.
- `aliases`, `opaqueIds`, and `opaqueJson` (optional, default `[]`):
  `{ object, reason }` entries. `object` is `column:<table>.<column>` using the
  catalog's exact table and column spelling. `reason` is nonempty. Duplicate
  objects are configuration errors.
- Application-level `message` replaces the policy text only. Stale and
  mismatched-alias text stay fixed. The default severity is `error`. Set
  `severity: advisory` to adopt without failing `check`.

Type names are trimmed, stripped of one leading `pg_catalog.`, stripped of
repeated trailing `[]`, and stripped of numeric precision such as `(32)`,
`(10, 2)`, or `(10, -2)`. Unquoted text is lowercased, and unquoted spaces
collapse to one space. Text inside double quotes keeps its case, spaces, and
parentheses, so `"char"` does not collapse into `char` or `character`, and a
quoted mixed-case name stays distinct from its lowercase form.
A name that starts with `interval` and then ends or continues
with a space is built in; `intervals` is not. Object references are
case-sensitive against catalog names. An unquoted identifier in an alias
expression folds to lowercase before that comparison. A quoted identifier
matches the catalog name exactly.

## Valid example

A primary key, a foreign key (including one that is not validated, or a
composite key), and an identity column (`a`, `d`, `always`, or `by default`)
are exempt from identifier findings and need no exception. A `uuid[]` column
that is a primary key still reports the array finding. A generated or default
copy of a primary or foreign key, and a `CHECK` with a direct `=` to the
primary key, are quiet only when an `aliases` entry names that column.
Reviewed tokens and JSON columns are quiet when `opaqueIds` or `opaqueJson`
names them.

```yaml
# .no-mistakes.yml
rules:
  - rule: postgres-relational-storage
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      aliases:
        - object: column:orders.parent_id
          reason: check keeps the column equal to the primary key
      opaqueIds:
        - object: column:orders.token
          reason: opaque session token, not a row reference
      opaqueJson:
        - object: column:orders.note
          reason: reviewed provider payload
```

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "id": { "dataType": "uuid", "ordinalPosition": 1 },
        "customer_id": { "dataType": "uuid", "ordinalPosition": 2 },
        "parent_id": { "dataType": "uuid", "ordinalPosition": 3 },
        "token": { "dataType": "uuid", "ordinalPosition": 4 },
        "note": { "dataType": "jsonb", "ordinalPosition": 5 }
      },
      "primaryKey": { "columns": ["id"] },
      "foreignKeys": {
        "orders_customer_id_fkey": {
          "columns": ["customer_id"],
          "referencedTable": "customers",
          "referencedColumns": ["id"],
          "validated": true
        }
      },
      "checkConstraints": {
        "orders_parent_id_check": { "definition": "CHECK ((parent_id = id))" }
      }
    }
  }
}
```

## What it requires

For each logical table, the rule looks at each column and reports at most one
policy finding, in this order:

1. The element type is `uuid` and the type is an array, including `uuid[][]`:
   `column is a uuid[] array; model each reference as a child row with a foreign key`.
2. The element type is not a built-in PostgreSQL type, a catalog enum, or an
   `allowedTypes` / `encodedIdTypes` entry. The message keeps the original
   `dataType`. Enum matching uses that same spelling of the catalog key.
   The unqualified name matches only when the enum is in the catalog schema.
   A dot inside double quotes stays in that name.
   An unqualified name does not match an enum from another schema.
3. The column is scalar `uuid` or a scalar encoded-id type, and it is not the
   table's primary key, not part of any foreign key, and not an identity column:
   `column is a <type> identifier with no foreign key; add a foreign key, or list it under opaqueIds or aliases with a reason`.
4. The column is scalar `json` or `jsonb`:
   `column is <json|jsonb> and is not listed in opaqueJson with a reason`.

`json[]`, `jsonb[]`, and encoded-id arrays such as `user_id[]` are known arrays.
They are not the JSON review and not identifier findings.
[`postgres-array-columns`](postgres-array-columns.md) covers other arrays.

An `aliases` entry suppresses an identifier finding only when the column is a
generated foreign-key alias or a self-root alias. A generated foreign-key alias
has a `generatedExpression` or `defaultExpression` that parses to one column,
and that column participates in a foreign key on the same table. A self-root
alias is the same kind of expression pointing at a primary-key column, or a
`CHECK` constraint (validated or not) with a direct `=` between this column and
a primary-key column, including inside `AND`. An `OR`, a cast, a function call,
or a `NOT` around the comparison does not count. An unparsed check does not
count. If the entry names an identifier the rule would still report and the
shape does not match, the rule reports the identifier and
`alias entry <object> is not a generated foreign-key or self-root alias`.

`opaqueIds` suppresses only an identifier finding. `opaqueJson` suppresses only
a JSON finding. A column that is exempt because it is a primary key, foreign
key, or identity column is not an identifier finding, so an exception on it is
unused. An exception that names a missing column, or a column that would not be
reported, is unused too.

Unused entries are `unused-allow-entry` diagnostics on their configuration
entries under the shared `reportUnusedAllowEntries` policy. A custom `message`
does not replace them. When both `opaqueIds` and a valid alias name the same
identifier, both are used and the finding is suppressed once. When `opaqueIds`
covers the column and the alias shape does not match, the identifier stays
suppressed, the mismatch is not reported, and the alias entry is unused.

## Counterexample

`coupon_ids` is `uuid[]`, `owner_id` is a UUID with no foreign key, `login` is
an encoded id with no foreign key, `payload` is `jsonb` without a review, and `kind`
is not a built-in type, a catalog enum, or an allowed type:

```yaml
# .no-mistakes.yml
rules:
  - rule: postgres-relational-storage
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      encodedIdTypes:
        - type: user_id
          reason: prefixed user identifiers stored as text
```

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "id": { "dataType": "uuid", "ordinalPosition": 1 },
        "coupon_ids": { "dataType": "uuid[]", "ordinalPosition": 2 },
        "owner_id": { "dataType": "uuid", "ordinalPosition": 3 },
        "login": { "dataType": "user_id", "ordinalPosition": 4 },
        "payload": { "dataType": "jsonb", "ordinalPosition": 5 },
        "kind": { "dataType": "widget_kind", "ordinalPosition": 6 }
      },
      "primaryKey": { "columns": ["id"] }
    }
  }
}
```

Findings name `column:<table>.<column>` on the column's defining migration line.

## Fix

Give each row reference a foreign key, or replace a `uuid[]` column with a
child table that has a foreign key to the parent and a foreign key to the
referenced row. Replace an unknown type
with a built-in type, an enum declared in the catalog, or an `allowedTypes`
entry that explains the extension or domain. For a token, cursor, protocol id,
or audit snapshot that is not a row reference, add an `opaqueIds` entry with a
reason. For a JSON document that should stay JSON, add an `opaqueJson` entry
with a reason. For a generated copy of a key, or a `CHECK` whose shape is a
direct `=` between the column and the primary key, add an `aliases` entry
with a reason. That shape does not prove the column equals the primary key
on every row: a `NOT VALID` check skips existing rows, and a null result
still passes. Remove exceptions that no longer match a reported column. There
is no automatic fix because choosing the target table and the exception reason
is a schema decision.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an
analysis warning (`requested effort low; effective effort max because this rule
has no low implementation`) and runs the rule at `max`.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-relational-storage` or
`-- no-mistakes-disable-next-line postgres-relational-storage`. A file-level directive
suppresses findings anchored to that migration.

`opaqueIds`, `opaqueJson`, and `aliases` default to empty lists. Each entry
needs an exact `column:<table>.<column>` object and a nonempty `reason`.
Duplicate entries, objects that are not `column:<table>.<column>`, empty
reasons, and non-scalar type names are configuration errors. Unused entries use
the shared `unused-allow-entry` diagnostic so exceptions stay current.

Catalog JSONC also supports `no-mistakes-disable-file`,
`no-mistakes-disable-line`, and `no-mistakes-disable-next-line` for this rule.
For a catalog-only finding, place the directive at the column's key in the saved JSONC catalog. See
[suppressions](../docs/configuration/suppressions.md).

## Related rules

- [`postgres-array-columns`](postgres-array-columns.md) flags array columns other than the `uuid[]` relationship this rule reports.
- [`postgres-json-relation-ids`](postgres-json-relation-ids.md) flags relation ids stored inside JSON values.
- [`postgres-key-column-types`](postgres-key-column-types.md) controls primary-key and foreign-key column types.
- [`postgres-polymorphic-target`](postgres-polymorphic-target.md) flags type/id column pairs whose identifier has no foreign key.
