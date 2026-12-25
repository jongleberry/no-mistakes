<!-- cspell:ignore xuser xdelivery -->

# `postgres-column-naming`

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Checks column names in PostgreSQL schema facts against configured type
patterns, foreign-key target names, reserved suffixes, and required foreign
keys. A name should say what the column holds: timestamps end in `_at`, a
boolean reads as a predicate, and a foreign key names its target.

With only the migration scope configured, the rule reports nothing. Migration SQL can
also supply schema facts; a saved catalog or live database can supplement them.
Type rules,
foreign-key checks, forbidden names, and `requireForeignKey` stay off until
configured. There is no built-in table or column list.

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
  - rule: postgres-column-naming
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      typeRules:
        - types: ["timestamp with time zone", "timestamp without time zone"]
          namePattern: "_at$"
          hint: "end timestamp columns in _at"
      foreignKeys:
        targetMatch: last-word
```

## Why and when

Use this rule when a schema snapshot is the source of truth for column names.
It catches a timestamp named `due`, a boolean named `active`, a foreign key
named `item_id` that points at `articles`, and a `uuid` column named
`reviewer_user_id` that has no foreign key. Deliberate exceptions stay in
`allow` or `requireForeignKey.exempt`, each with a reason.

## What it catches/requires

For a built-in array alias in a migration, `typeRules`, `nameTypeRules`, and
`foreignKeys.requireForeignKey` compare the authored spelling. For example,
use `pg_catalog._uuid` to match a column declared that way. Listing only
`uuid[]` misses that declaration.

`typeRules` require a column whose type is one of `types` to match
`namePattern`. `nameTypeRules` are the reverse: a matching name must use one
of the listed `types`, or must not use any of `forbiddenTypes` (set one or the
other on each entry, never both). Comparison is case-insensitive and normalizes
PostgreSQL type aliases (such as `decimal`, `dec`, `float4`, `float8`, `float`,
`int4`, `bool`, `varchar`, and `timestamptz`, with modifiers or arrays) to the
same canonical spelling that migration replay produces. A parenthetical length
or precision, such as `character varying(2048)`, `numeric(2,-3)`, or `timestamp(6) with time
zone`, matches the base type `character varying` or `timestamp with time
zone`. An array type such as `boolean[]` does not match `boolean`. Every
matching entry reports. `forbiddenColumnNames` reports the first matching
pattern. When migration replay cannot resolve a column type, the rule warns
and defers `typeRules` and `nameTypeRules` for that column. It still checks
`forbiddenColumnNames`.

A single-column foreign key, other than a column named `id`, must end with a
configured `targetSuffixes` suffix when the referenced table is listed. A column equal to the suffix without its leading `_` also matches: `user_id`
passes `_user_id`, while `xuser_id` does not. A table is
listed by its name without SQL quoting: `Users` for `"Users"`, and `other.Users`
for a schema-qualified reference.
Otherwise, when `targetMatch` is `last-word` or `full-name`, the name must end
with the referenced column and the remaining word or words must match the
singular target name. Schema-qualified references derive the default target
name from the relation after the final dot; configured `targetNames` still
match the full relation name. Repeating a referenced column of more than one word,
such as `external_id`, skips that check only when that column itself names
the target, such as `github_account_id` on `github_accounts`. With
`foreignKeys.allowReferencedColumnName: true`, the repeated key need not name
the target: `provider_user_id` on `provider_accounts`, `delivery_key` on
`delivery_records`, and `post_id` on `post_recommendations` are accepted. The
referenced key must have at least two non-empty `_` words and cannot be `id`.
The referencing name must equal the key or end in `_<key>`;
`source_delivery_key` passes, while `xdelivery_key` does not. Explicit
`targetSuffixes` still take precedence. `targetNames`
can replace that singular name using `$1`
through `$9`. This check always skips composite foreign keys. It skips
self-references unless `checkSelfReferences` is set; that option does not
enable composite-key checks.

`reservedSuffixes` require the column to be the sole column of a foreign key
to one of `tables`. With `followCompositeForeignKeys`, a composite foreign key
that leads to one of those tables also counts. Write a table name without SQL
quotes: `Users` for `"Users"`, `other.Users` for `other."Users"`.
`requireForeignKey` requires a
matching column to appear in some foreign key. Generated columns are always
skipped by that check. Tables matching `ignoreTablePatterns` are not checked.

## Options and defaults

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).
describes unavailable-input skips. `typeRules`,
`nameTypeRules`, `ignoreTablePatterns`, `forbiddenColumnNames`, and `allow`
default to `[]`. `skipGeneratedColumns` defaults to `false`.
`foreignKeys.targetMatch` defaults to `off`. `foreignKeys.checkSelfReferences`,
`foreignKeys.followCompositeForeignKeys`, and
`foreignKeys.allowReferencedColumnName` default to `false`.
`foreignKeys.singular` defaults to `{}`. `foreignKeys.targetSuffixes`,
`foreignKeys.reservedSuffixes`, and `foreignKeys.targetNames` default to `[]`.
`foreignKeys.requireForeignKey` defaults to unset, which turns the check off.

Empty `types` or `forbiddenTypes`, setting both `types` and `forbiddenTypes` on
the same `nameTypeRules` entry, an empty or invalid pattern, an empty hint, a duplicate
suffix, pattern, or allow object, an unknown `targetMatch`, an unknown option
key, and a `$n` past the pattern's groups fail configuration. An allow or
exempt entry needs a non-empty reason. An `include` or `exclude` list that
does not select `schemaCatalogPath` skips that catalog. A rule `message`
is shown before the built-in finding text.

```yaml
# Partial: under the rule's `options`
nameTypeRules:
  - namePattern: '(^|_)price($|_)'
    forbiddenTypes: ['numeric', 'real', 'double precision']
    hint: 'store money in minor units using bigint'
```

## Valid example

`invoices.due_at` with type `timestamp with time zone` matches `_at$`.
`projects.owner_user_id` ends in `_user_id` when that suffix is required for
`users`; the bare `user_id` also passes. `bookmarks.article_id` referencing `articles` matches `last-word`.
`import_rows.batch_id` referencing `import_batches` matches `last-word` and
fails `full-name`. `premium_accounts.id` and a self-reference
`categories.parent_id` are skipped while `checkSelfReferences` is false.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "invoices": {
      "columns": {
        "due_at": {
          "dataType": "timestamp with time zone"
        }
      }
    },
    "users": {
      "columns": { "id": { "dataType": "uuid" } }
    },
    "premium_accounts": {
      "columns": { "id": { "dataType": "uuid" } },
      "foreignKeys": {
        "premium_accounts_user_fkey": {
          "columns": ["id"], "referencedTable": "users",
          "referencedColumns": ["id"]
        }
      }
    },
    "categories": {
      "columns": {
        "id": { "dataType": "uuid" },
        "parent_id": { "dataType": "uuid" }
      },
      "foreignKeys": {
        "categories_parent_id_fkey": {
          "columns": ["parent_id"], "referencedTable": "categories",
          "referencedColumns": ["id"]
        }
      }
    }
  }
}
```

## Counterexample

`invoices.due` (`timestamp with time zone`) does not match `_at$`.
`projects.owner_id` referencing `users` does not end in `_user_id` or
`_by_id`; `projects.xuser_id` also fails `_user_id`. With
`allowReferencedColumnName: true`, `currency` referencing `currencies.code`
and `item_id` referencing `articles.id` still fail target matching.
`bookmarks.item_id` referencing `articles` does not end in
`article_id` when `targetMatch` is `last-word`. `sessions.reviewer_user_id`
(`uuid`) with no foreign key uses a reserved `_user_id` suffix.
`comments.target_table` matches a forbidden table-name pattern.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "invoices": {
      "columns": {
        "due": {
          "dataType": "timestamp with time zone"
        }
      }
    }
  }
}
```

## Fix

Rename the column so the name matches the type rule or the foreign-key target,
or add the missing foreign key. A keyset cursor, an external id, or the URL
registry's own `url` column stays as it is: add an `allow` entry or a
`requireForeignKey` exempt pattern with a reason. Drop a stale allow or exempt
entry when it no longer matches a finding or a column.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. The rule reads the schema produced by migration replay.

### Unanalyzable inputs

When replay leaves facts unknown, the rule skips the checks that depend on them and reports a warning. A saved catalog or live connection can supply those facts.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-column-naming` or
`-- no-mistakes-disable-next-line postgres-column-naming`. A file-level directive
suppresses findings anchored to that migration.

Schema snapshots accept strict JSON plus JSONC comments, without trailing
commas. Column findings use the line with the column's key. Put a next-line
directive above that line, or a line directive at its end. A file directive
disables this rule for the whole catalog. For example:

```jsonc
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        // no-mistakes-disable-next-line postgres-column-naming: this is a calendar day
        "shipped_on": {
          "dataType": "timestamp with time zone"
        }
      }
    }
  }
}
```

Suppress a finding with `allow` when comments are not appropriate:

```yaml
# Partial: under the rule's `options`
allow:
  - object: "column:sessions.expires"
    reason: "Name mirrors an external protocol field"
```

One allow entry covers every finding on that object. An unused entry reports
`stale postgres-column-naming allow entry`. An unused
`requireForeignKey.exempt` pattern reports
`stale postgres-column-naming foreignKeys.requireForeignKey.exempt entry`. Both
findings are on the line of the entry in the config file.

## Related rules

`postgres-object-naming` checks tokens, spelling, and plural object names.
`postgres-fk-index` requires an index on a foreign key. `postgres-require-fk-on-delete`
requires an `ON DELETE` action. This rule does not rename columns or choose
an `ON DELETE` action.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. Entries outside the checked scope stay silent;
uncertain or partial selector coverage cannot prove staleness. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

When `reportUnusedAllowEntries` is enabled, `ignoreTablePatterns` entries are audited as
exceptions. A pattern is used only when it suppresses a finding after the rule's
positive selectors and column eligibility checks. Matching a compliant object
alone leaves the entry stale. Every overlapping pattern that suppresses the same
finding counts as used. Remove stale patterns to keep exceptions tied to current
policy violations. Stale entries use the shared `unused-allow-entry` diagnostic
and point to the configuration entry; only a successfully checked complete
catalog can establish that an entry is stale. An excluded, unreadable, malformed,
or partial catalog cannot establish staleness.

## Stale allowances after rollback

Rollback to the savepoint undoes the cascading drop. Complete column evidence exposes the unused foreign-key exemption and both opaque-column entries.

The saved migration uses `stale.yml`, which applies the settings from `stale-allowances/check.yml` with `unanalyzable: ignore`.

```sql
CREATE SCHEMA app;
CREATE TABLE app.items (item_id integer);
BEGIN;
SAVEPOINT keep_columns;
DROP ROUTINE IF EXISTS app.retired() CASCADE;
ROLLBACK TO SAVEPOINT keep_columns;
COMMIT;
```

Before #6353 (9577a3515)

```console
$ no-mistakes check --root test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/rollback-relation --config stale.yml --format json
postgres-column-naming skipped checks with incomplete migration evidence; supply --connection-env or schemaCatalogPath to resolve unknown facts
postgres-relational-storage skipped checks with incomplete migration evidence; supply --connection-env or schemaCatalogPath to resolve unknown facts
{"advisories":[],"codebase":[],"integration":[],"queues":[],"react":[],"rules":[],"warnings":["postgres-column-naming skipped checks with incomplete migration evidence; supply --connection-env or schemaCatalogPath to resolve unknown facts","postgres-relational-storage skipped checks with incomplete migration evidence; supply --connection-env or schemaCatalogPath to resolve unknown facts"]}
exit 0
```

After #6353 (output of the current version)

```console
$ no-mistakes check --root test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/rollback-relation --config stale.yml --format json
{"advisories":[],"codebase":[],"integration":[],"queues":[],"react":[],"rules":[{"file":"stale.yml","line":14,"message":"stale postgres-column-naming foreignKeys.requireForeignKey.exempt entry: ^legacy_id$; nothing needs it, so remove the entry","rule":"postgres-column-naming","target":"^legacy_id$"},{"file":"stale.yml","line":20,"message":"stale postgres-relational-storage opaqueIds entry: column:items.legacy_id; nothing needs it, so remove the entry","rule":"postgres-relational-storage","target":"column:items.legacy_id"},{"file":"stale.yml","line":23,"message":"stale postgres-relational-storage opaqueJson entry: column:items.legacy_payload; nothing needs it, so remove the entry","rule":"postgres-relational-storage","target":"column:items.legacy_payload"}],"skills":[{"name":"postgresql-rules","rules":["postgres-column-naming","postgres-relational-storage"]}],"warnings":[]}
exit 1
```
