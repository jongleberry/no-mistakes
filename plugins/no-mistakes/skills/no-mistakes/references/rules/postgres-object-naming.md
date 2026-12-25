<!-- cspell:ignore itms ordr xamazon -->

# `postgres-object-naming`

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Checks PostgreSQL object names in a schema snapshot against configured
patterns, plural forms, denied tokens, and spelling. Naming conventions such
as `idx_<table>__<columns>` stay readable when long table names are
abbreviated: every word remains, in order, starting with its first letter.

With only the migration scope configured, the rule reports nothing. Patterns, plural
checks, denied tokens, spelling, `tableMinWords`, and double-underscore
checks stay off until configured.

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
  - rule: postgres-object-naming
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      patterns:
        index: "^idx_{table}__[a-z0-9_]+$"
        uniqueIndex: "^(idx|uq)_{table}__[a-z0-9_]+$"
        trigger: "^trigger_[a-z0-9_]+$"
        function: "^fn_[a-z0-9_]+$"
        triggerFunction: "^fn_(reject|update|project|create|lock)_[a-z0-9_]+$"
        view: "^view_[a-z0-9_]+$"
        materializedView: "^mv_[a-z0-9_]+$"
        table: "^[a-z][a-z0-9_]*$"
        column: "^[a-z][a-z0-9_]*$"
        enum: "^[a-z][a-z0-9_]*$"
      checkConstraintBackedIndexes: false
      tableMinWords: 2
      abbreviations:
        enabled: true
        minLetters: 3
      plural:
        enabled: true
        objects: [table, enum]
        irregularPlurals: { person: people, child: children }
        uncountable: [data, metadata, feedback, media]
        nonPluralTokens: [status, analysis, sms, news, series]
        ignorePatterns: ["^link__"]
      deniedTokens:
        - token: cfg
          replacement: configuration
        - token: tmp
          replacement: temporary
      spelling:
        acknowledgement: acknowledgment
      doubleUnderscore:
        allowPattern: "^link__[a-z0-9]+(_[a-z0-9]+)*__[a-z0-9_]+__[a-z0-9_]+$"
```

Patterns are not anchored for you. Write `^` and `$` when the whole name
must match. `{table}` is allowed only in `index`, `uniqueIndex`, and
`trigger` patterns.

## Why and when

Use this rule when a schema snapshot is the source of truth for table, column,
index, trigger, function, view, and enum names. It keeps abbreviations from
collapsing into initialisms and keeps plural, spelling, and `__` conventions
in one place.

## What it catches/requires

Each configured `patterns` kind is applied with `Regex::is_match`. Unset kinds
are not checked. Tables and partitioned tables use `table`. Columns use
`column`. A unique index uses `uniqueIndex` when that pattern is set, and
`index` otherwise. Trigger functions must match `function` and, when set,
`triggerFunction`. Functions that return `event_trigger` use
`triggerFunction` as well. Materialized views use `materializedView` and do not fall
back to `view`. Schema-qualified snapshot keys are checked by their last
identifier. Quoted function names keep parentheses that sit inside the quotes.
A spelling value must not be empty. Finding targets and `allow` entries keep the full snapshot key.
An inline flag such as `(?i)` that is still active at `{table}` applies to
both sides. That includes a flag in the middle of the prefix, such as
`^idx_(?i){table}__[a-z]+$`. `{table}` inside a verbose-mode `#` comment is
not a placeholder, including inside a scoped group such as `(?x:...)`, and
neither is a flag written inside that comment. A verbose flag turned on
inside a group ends when that group ends, so a later `#` stays literal.
`{table}` cannot sit next to a boundary wrapped in a group such as `(?:\b)`.
`{table}` cannot sit next to a zero-width assertion such as `\b` or `\z`,
including when verbose mode ignores the space between them. A `{table}`
match has to cover its
whole prefix and suffix, so a multiline `$` cannot stop at an earlier line.

`{table}` stands for the unqualified owning table. A matching abbreviation
keeps every word, in order, with the first letter and at least `minLetters`
characters taken from the word. The mismatch text suggests one abbreviation
per word: keep the first character and the later consonants, then use a prefix
of the original word when that skeleton is shorter than `minLetters`. At
`minLetters: 3`, `order_line_items` is suggested as `ordr_lin_itms`. Tokens inside a matched `{table}` middle are
skipped only when that token also appears in the real table name. An
abbreviation-only token, such as a denied `cfg` standing in for
`configuration`, is still reported.

A denied token already inside its configured replacement is accepted when the
whole replacement aligns on `_` boundaries at that occurrence. With
`deniedTokens: [{token: ses, replacement: amazon_ses}]`,
`amazon_ses_bounce_events`, `prefix_amazon_ses`, and columns, indexes, or enums
using `amazon_ses` pass. `ses_bounce_events`, `bounce_ses_events`,
`amazon_x_ses_events`, and `xamazon_ses_events` fail. Each occurrence is checked:
`amazon_ses_ses_events` still reports its second `ses`. Matching ignores ASCII
case, as token denial does. Single-word replacements retain the same behavior:
`{token: cfg, replacement: configuration}` reports `app_cfg_values`.

Plural checks, when enabled, require the last word to be plural and reject
other plural words unless they are uncountable. A last word that ends in `us` or
`is` can be plural (`menus`, `apis`) or singular (`status`, `bonus`), so it is
reported only when `plural.nonPluralTokens` or a key of
`plural.irregularPlurals` lists it. `tableMinWords` counts `_`
words on tables only. The suggestion adds enough `owner` and `part` prefixes
to reach that minimum. When `doubleUnderscore` is present, `__` in a table,
view, or enum must match `allowPattern`, or every `__` is reported if the
pattern is omitted.

## Options and defaults

The loader rejects unknown keys in the `doubleUnderscore` option. Use
`allowPattern` to specify the exception regex.

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements). `patterns.<kind>` defaults to unset.
`tableMinWords` defaults to unset and, when set, must be from 1 to 32.
`checkConstraintBackedIndexes` defaults to
`false`. `abbreviations.enabled` defaults to `false`. `abbreviations.minLetters`
defaults to `3`. `plural.enabled` defaults to `false`. `plural.objects`
defaults to `[table]`. `plural.irregularPlurals` defaults to `{}`.
`plural.uncountable` and `plural.nonPluralTokens` default to `[]`.
`plural.ignorePatterns` defaults to `[]`. `deniedTokens` defaults to `[]`.
`spelling` defaults to `{}`. `doubleUnderscore` defaults to unset.
`doubleUnderscore.allowPattern` defaults to unset when the key is present, and
then every `__` is reported. `allow` defaults to `[]`. `include`, `exclude`, and `projects` filter
`schemaCatalogPath`. A `message` is shown before the finding text, which keeps
its `file: object:` locator.

Unknown pattern kinds, invalid regexes, `{table}` outside index, unique index,
and trigger patterns, `tableMinWords` outside 1 to 32, `minLetters` below 1, an empty or
unknown `plural.objects` list, empty irregular keys or values, an irregular
plural equal to its singular form ignoring ASCII case, a multi-word irregular
plural, duplicate irregular keys ignoring ASCII case, an irregular value
that is also a key, an irregular singular that is also uncountable, an irregular key that
is more than one word, a multi-word `uncountable` or `nonPluralTokens` entry,
empty or duplicate
denied tokens, a denied token that is more than one word, an empty
denied-token replacement, a denied-token replacement that is also a denied token, a denied token that is also a spelling key, a denied-token replacement equal to its token
ignoring ASCII case, a spelling key equal to its value ignoring ASCII case,
an empty spelling value, a spelling value that is also a key,
a spelling key that is more than one word, duplicate
spelling keys ignoring ASCII case, and allow entries
with an empty reason, a duplicate object, or an invalid object ref are
configuration errors.

## Valid example

`idx_ord_line_itms__order_id` on `order_line_items` matches
`^idx_{table}__[a-z0-9_]+$` when abbreviations are enabled.
`account_people` ends in the irregular plural `people`. The primary index
`orders_pkey` on `user_orders` is treated as constraint-backed even though the
snapshot omits `constraintBacked`. It is skipped while
`checkConstraintBackedIndexes` stays at its default `false`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "order_line_items": {
      "columns": {
        "order_id": {
          "dataType": "bigint"
        }
      },
      "indexes": {
        "idx_ord_line_itms__order_id": {
          "unique": false
        }
      }
    },
    "account_people": {},
    "user_orders": {
      "indexes": {
        "orders_pkey": {
          "unique": true,
          "primary": true
        }
      }
    }
  }
}
```

## Counterexample

The first case has an index name that does not match the configured pattern.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "order_line_items": {
      "columns": { "order_id": { "dataType": "bigint" } },
      "indexes": { "idx_oli__order_id": { "unique": false } }
    }
  }
}
```

`invoice_line` ends in the singular `line`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": { "invoice_line": {} }
}
```

`app_cfg_values` contains the denied token `cfg`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": { "app_cfg_values": {} }
}
```

The findings include:

- `index name does not match pattern ^idx_{table}__[a-z0-9_]+$`
- `table name must end in a plural word; "line" is singular`
- `name uses denied token "cfg"; use "configuration"`

## Fix

Rename the object so it matches the configured pattern, using the suggested
abbreviation when `{table}` is shortened. Pluralize the last word, replace a
denied token or misspelling, and add words until `tableMinWords` is met.
Reserve `__` for names that match `allowPattern`.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. The rule reads the schema produced by migration replay.

### Unanalyzable inputs

When replay leaves facts unknown, the rule skips the checks that depend on them and reports a warning. A saved catalog or live connection can supply those facts.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-object-naming` or
`-- no-mistakes-disable-next-line postgres-object-naming`. A file-level directive
suppresses findings anchored to that migration.

For an intentional exception, add an entry under the rule's `options.allow`:

```yaml
# Partial: under the rule's `options`
allow:
  - object: "table:legacy_cfg_values"
    reason: "Name owned by an external replication tool"
```

Snapshot findings have no source comments. Suppress one object with `allow`:

```yaml
# Partial: under the rule's `options`
allow:
  - object: table:accounts
    reason: core entity owned by this service
```

An allow entry that matches nothing is reported as
`stale postgres-object-naming allow entry`. `no-mistakes-disable-line`,
`no-mistakes-disable-next-line`, and `no-mistakes-disable-file` apply to
source findings; this rule reports snapshot objects, so use `allow`.

## Related rules

[`postgres-conflict-ordering`](postgres-conflict-ordering.md) and
[`postgres-lock-ordering`](postgres-lock-ordering.md) read the same schema
catalog. Column type suffixes, foreign-key names, and identifier length are
separate checks.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. Entries outside the checked scope stay silent;
uncertain or partial selector coverage cannot prove staleness. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

`plural.ignorePatterns` entries count as used only when they suppress a plural
naming finding for a configured object kind. Every matching entry counts, including
overlapping expressions. A pattern that only matches an already plural name is
stale. `unused-allow-entry` reports stale patterns on their configuration entries;
remove them to keep naming exceptions intentional. Auditing requires enabled
plural checking and complete names for the configured object kinds. Ordering-only
catalogs and excluded catalog paths cannot prove an entry stale.

When `plural.objects` is `[table]`, a conditional `CREATE TYPE ... AS ENUM`
does not prevent the audit. If the only table is `jobs`, remove the unused
`^retired_jobs$` pattern from `plural.ignorePatterns`. If `plural.objects`
includes `enum`, the audit also needs a complete list of enum names.
