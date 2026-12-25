# `postgres-relational-storage`

<!-- cspell:ignore citext bpchar uuidv nonnulls -->

## Setup

Use `postgres-relational-storage` with live evidence or a catalog path to flag
unknown column types, `uuid[]` columns, UUID or encoded-id columns without a
foreign key, optional unbacked sole UUID primary keys and composite primary key
members, and `json` / `jsonb`
columns that have not been reviewed. Exceptions accept an exact
`column:<table>.<column>` object or a `pattern` regex matched against
`<table>.<column>`, with a reason.

## Why and when

Flag columns that store relationships outside a foreign key. A complete schema
catalog reports an unknown column type, a `uuid[]` column, a UUID or encoded-id
column with no foreign key, an optional unbacked sole UUID primary key or
composite primary key member, a
`json` or `jsonb` column that has not been reviewed, and an exception or name
pattern that no longer matches a column the rule covers.

This rule reads schema facts prepared from configured migration SQL and an
optional saved catalog or live database supplement. Product-specific types,
name patterns, and reviewed exceptions are parameters. The rule is off until
configured. See the
[schema supplement guide](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for input selection and skip behavior.

## Options and defaults

Add this scope for the migration-backed check.

```yaml
postgresCatalog:
  schema: public
  sqlInclude: ["db/migrations/**/*.sql"]
```

The examples below use a saved catalog as their schema input. When using a
migration scope, omit the example's `schemaCatalogPath` unless you need to
supplement unknown facts. If the rule warns about an unresolved migration
column type, include its declaration in `postgresCatalog.sqlInclude` or supply a
compatible catalog. Type-dependent policy and alias checks wait for that
evidence. A proven primary key cannot use an `aliases` or `opaqueIds`
exception, so those entries can still be stale. An `opaqueJson` exception waits
for the column type, and a `sharedPrimaryKeys` or `compositePrimaryKeys`
exception waits for unresolved primary keys.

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
      encodedIdNamePatterns:
        - pattern: _key$
          reason: text columns ending in _key store encoded entity ids
      aliases:
        - object: column:orders.parent_id
          reason: check keeps the column equal to the primary key
        - pattern: ^audit_.*\.target_id$
          reason: generated COALESCE target across audit tables
      opaqueIds:
        - object: column:orders.token
          reason: opaque session token, not a row reference
        - pattern: \.lease_token$
          reason: opaque lease tokens across tables
      opaqueJson:
        - object: column:orders.note
          reason: reviewed provider payload
      checkJson: true
      checkSharedPrimaryKeys: false
      sharedPrimaryKeys: []
      checkCompositePrimaryKeys: false
      checkGeneratedCompositePrimaryKeys: false
      compositePrimaryKeys: []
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
- `encodedIdNamePatterns` (optional, default `[]`): `{ pattern, reason }`
  entries. `pattern` is a nonempty regular expression matched against the
  column name for scalar PostgreSQL text types (`text`, `varchar`,
  `character varying`, `char`, `character`, `bpchar`). Non-text columns and
  text arrays are ignored. A pattern that matches no scalar text column in any
  logical table is reported as stale.
- `aliases`, `opaqueIds`, `opaqueJson`, `sharedPrimaryKeys`, and
  `compositePrimaryKeys` (optional, default `[]`): each entry sets exactly one of `object`
  (`column:<table>.<column>`) or `pattern` (a regular expression matched against
  `<table>.<column>`), plus a nonempty `reason`. Setting both `object` and
  `pattern`, setting neither, duplicate objects or patterns, or invalid regexes
  fail at startup.
- `checkJson` (optional, default `true`): set to `false` to turn off the JSON
  review alone while keeping all other checks active. Setting `checkJson: false`
  with a nonempty `opaqueJson` list fails at startup.
- `checkSharedPrimaryKeys` (optional, default `false`): set to `true` to report
  sole scalar `uuid` primary keys that have no foreign key and no generator
  (`identity`, `uuidv7()`, `gen_random_uuid()`). Setting `sharedPrimaryKeys`
  while `checkSharedPrimaryKeys` is `false` fails at startup.
- `checkCompositePrimaryKeys` (optional, default `false`): set to `true` to
  report members of a composite primary key that are identifiers (scalar `uuid`,
  an `encodedIdTypes` type, or text matching `encodedIdNamePatterns`), are in no
  foreign key, and have no generator (`identity`, `uuidv7()`,
  `gen_random_uuid()`). Other defaults, such as `uuid_generate_v4()`, a cast, or
  `nextval(...)`, and stored generated columns do not count. Setting
  `compositePrimaryKeys` while `checkCompositePrimaryKeys` is `false` fails at
  startup.
- `checkGeneratedCompositePrimaryKeys` (optional, default `false`): set to
  `true` to also report those members when their default is `uuidv7()` or
  `gen_random_uuid()`. An identity member and a member in a foreign key stay
  quiet. The rule cannot tell a row's own id from a reference, so it reports
  both; list own ids in `compositePrimaryKeys`, for example with the pattern
  `\.id$`. Setting it while `checkCompositePrimaryKeys` is `false` fails at
  startup.
- Application-level `message` is shown before the text of every finding, stale
  and mismatched-alias reports included. The default severity is `error`. Set
  `severity: advisory` to adopt without failing `check`.

Type names are trimmed, stripped of one leading `pg_catalog.`, stripped of
repeated trailing `[]`, and stripped of numeric precision such as `(32)`,
`(10, 2)`, or `(10, -2)`. Unquoted text is lowercased, and unquoted spaces
collapse to one space. Text inside double quotes keeps its case, spaces, and
parentheses, so `"char"` does not collapse into `char` or `character`, and a
quoted mixed-case name stays distinct from its lowercase form.
A name that starts with `interval` and then ends or continues
with a space is built in; `intervals` is not. Object references and regex
patterns are case-sensitive against catalog names. An unquoted identifier in an
alias expression folds to lowercase before that comparison. A quoted identifier
matches the catalog name exactly.

## Valid example

A primary key (unless `checkSharedPrimaryKeys` or `checkCompositePrimaryKeys`
is enabled), a foreign key
(including one that is not validated, or a composite key), and an identity
column (`a`, `d`, `always`, or `by default`) are exempt from identifier
findings and need no exception. A `uuid[]` column that is a primary key still
reports the array finding. A generated or default copy of a primary or foreign
key, a generated `COALESCE(...)` alias backed by foreign keys and a validated
exactly-one `CHECK`, a generated `CASE` self-root alias backed by a validated
self-reference foreign key and sole primary key, and a `CHECK` with a direct
`=` to the primary key are quiet only when an `aliases` entry names or matches
that column. Reviewed tokens and JSON columns are quiet when `opaqueIds` or
`opaqueJson` names or matches them.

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
3. The column is scalar `uuid`, a scalar `encodedIdTypes` type, or a scalar
   text column matching `encodedIdNamePatterns`:
   - When `checkSharedPrimaryKeys` is `true` and the column is a sole scalar
     `uuid` primary key with no foreign key and no generator (`identity`,
     `uuidv7()`, `gen_random_uuid()`):
     `column is a sole uuid primary key with no foreign key and no generator (identity, uuidv7(), gen_random_uuid()); add a foreign key, add a generator, or list it under sharedPrimaryKeys with a reason`.
   - When `checkCompositePrimaryKeys` is `true` and the column is a composite
     primary key member with no foreign key and no generator:
     `column is a composite primary key member with no foreign key and no generator (identity, uuidv7(), gen_random_uuid()); add a foreign key, add a generator if it is the row's own id, or list it under compositePrimaryKeys with a reason`.
     With `checkGeneratedCompositePrimaryKeys: true`, only an identity counts as
     a generator, and the message is
     `column is a composite primary key member with no foreign key, and checkGeneratedCompositePrimaryKeys does not accept a uuidv7() or gen_random_uuid() default in its place; add a foreign key, or list it under compositePrimaryKeys with a reason if it is the row's own id`.
   - Otherwise, when it is not the table's primary key, not part of any foreign
     key, and not an identity column:
     `column is a <type> identifier with no foreign key; add a foreign key, or list it under opaqueIds or aliases with a reason`.
4. When `checkJson` is `true`, the column is scalar `json` or `jsonb`:
   `column is <json|jsonb> and is not listed in opaqueJson with a reason`.

`json[]`, `jsonb[]`, and encoded-id arrays such as `user_id[]` are known arrays.
They are not the JSON review and not identifier findings.
[`postgres-array-columns`](postgres-array-columns.md) covers other arrays.

An `aliases` entry suppresses an identifier finding only when the column
matches one of these proven shapes:

- A `generatedExpression` or `defaultExpression` that parses to one column
  participating in a primary or foreign key on the same table.
- A `CHECK` constraint (validated or not) with a direct `=` between this column
  and a primary-key column, including inside `AND`. An `OR`, a cast, a function
  call, or a `NOT` around the comparison does not count.
- A `generatedExpression` that parses to `COALESCE(c1, c2, ...)` over two or
  more distinct table columns where every source column has a foreign key and a
  validated `CHECK` proves exactly one source is non-null (`num_nonnulls(...) = 1`,
  `num_nulls(...) = N - 1`, two-column `IS NOT NULL`/`IS NULL` `<>`, or
  disjoint `OR` branches of exact-one `AND` checks). When either proof is
  missing, the mismatch names which part is missing.
- A `generatedExpression` that parses to
  `CASE WHEN <parent> IS NULL THEN <pk> [ELSE NULL] END` (or the equivalent
  `IS NOT NULL` form) where `<parent>` has a validated self-reference foreign
  key to this column and `<pk>` is the table's sole primary key. When either
  proof is missing, the mismatch names which part is missing.

An unrecognized expression falls back to
`alias entry <object> is not a generated foreign-key or self-root alias`.

`opaqueIds` suppresses only an identifier finding, `opaqueJson` suppresses only
a JSON finding, `sharedPrimaryKeys` suppresses only a shared primary-key
finding, and `compositePrimaryKeys` suppresses only a composite primary-key
finding. A column that is exempt is not reported, so an exception on it is
stale. An exception or `encodedIdNamePatterns` entry that matches nothing is
stale:

`{config}: stale postgres-relational-storage <opaqueIds|opaqueJson|aliases|sharedPrimaryKeys|compositePrimaryKeys|encodedIdNamePatterns> entry: <object-or-pattern>; nothing needs it, so remove the entry`

The stale finding is on the line of the entry in the config file, and its
`target` is the object or pattern. A custom `message` is shown before it.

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
referenced row. Replace an unknown type with a built-in type, an enum declared
in the catalog, or an `allowedTypes` entry that explains the extension or
domain. For a token, cursor, protocol id, or audit snapshot that is not a row
reference, add an `opaqueIds` entry (exact `object` or `pattern`) with a
reason. For a JSON document that should stay JSON, add an `opaqueJson` entry
with a reason, or set `checkJson: false` if your policy allows JSON documents
without per-column review. For a sole UUID primary key flagged by
`checkSharedPrimaryKeys`, add a foreign key, add a generator (`uuidv7()` or
`gen_random_uuid()`), or list it in `sharedPrimaryKeys` with a reason. For a
composite primary-key member flagged by `checkCompositePrimaryKeys`, add a
foreign key, add a generator if it is the row's own id, or list it in
`compositePrimaryKeys` with a reason. With
`checkGeneratedCompositePrimaryKeys`, a generator is not a fix: add the foreign
key or the exception. For a
generated copy of a key, a `COALESCE` alias with foreign keys and a validated
exactly-one `CHECK`, a `CASE` self-root alias with a validated self-reference
foreign key and sole primary key, or a `CHECK` with a direct `=` to the primary
key, add an `aliases` entry with a reason. Remove exceptions and name patterns
that no longer match any covered column. There is no automatic fix because
choosing the target table and the exception reason is a schema decision.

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

`opaqueIds`, `opaqueJson`, `aliases`, `sharedPrimaryKeys`, and
`compositePrimaryKeys` default to empty lists. Each entry sets either an exact `column:<table>.<column>` `object` or a
`pattern` regex matched against `<table>.<column>`, plus a nonempty `reason`.
Conflicting options (`checkJson: false` with `opaqueJson`, `sharedPrimaryKeys`
without `checkSharedPrimaryKeys: true`, `compositePrimaryKeys` without
`checkCompositePrimaryKeys: true`, `checkGeneratedCompositePrimaryKeys` without
`checkCompositePrimaryKeys: true`, or an entry with both `object` and
`pattern`), duplicate entries, invalid regexes, empty reasons, and non-scalar
type names are configuration errors. Unused entries are reported as stale so
exceptions stay current.

Catalog JSONC also supports `no-mistakes-disable-file`,
`no-mistakes-disable-line`, and `no-mistakes-disable-next-line` for this rule.
For a catalog-only finding, place the directive at the column's key in the saved JSONC catalog. See
[suppressions](../docs/configuration/suppressions.md).

## Related rules

- [`postgres-array-columns`](postgres-array-columns.md) flags array columns other than the `uuid[]` relationship this rule reports.
- [`postgres-json-relation-ids`](postgres-json-relation-ids.md) flags relation ids stored inside JSON values.
- [`postgres-key-column-types`](postgres-key-column-types.md) controls primary-key and foreign-key column types.
- [`postgres-polymorphic-target`](postgres-polymorphic-target.md) flags type/id column pairs whose identifier has no foreign key.
