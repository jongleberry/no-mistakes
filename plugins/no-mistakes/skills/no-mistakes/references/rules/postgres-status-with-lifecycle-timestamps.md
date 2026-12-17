# `postgres-status-with-lifecycle-timestamps`

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

A stored status column next to lifecycle timestamps records the same fact
twice. `statusColumns` is required.

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

With catalog evidence and `statusColumns` set
and `lifecycleVerbs` left empty, the rule reports nothing, including no stale
allow entries.

The rule warns when an unresolved status or lifecycle type could change
whether a table matches. A catalog supplement that only confirms a domain
name leaves its underlying storage unresolved. A catalog alone can also
leave storage unknown. For example, with a threshold of two, a known
`failed_at timestamp` and a `sent_at event_time` of unknown storage warrant a
warning on the table and column. A known enum or a domain over text does not.
If known columns already meet the threshold, the
rule reports the table. If even all candidates together fall short, it stays silent.
Include the `CREATE DOMAIN` declaration in `postgresCatalog.sqlInclude` before the
table migration so replay can resolve the base type. For enums, include
`CREATE TYPE` or supply a catalog with the enum definition.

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
  - rule: postgres-status-with-lifecycle-timestamps
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      statusColumns: [status, state]
      lifecycleVerbs: [sent, failed, paid]
      minLifecycleColumns: 2
```

## Why and when

`status = 'sent'` with `sent_at IS NULL` means two writers disagreed. A
generated column, or an append-only history table when rows return to earlier
states, keeps one source of truth.

## What it catches/requires

The rule reads table columns from the schema catalog, including `generated`
and `data_type`. A stored status column is a column named in `statusColumns`
whose `generated` is not set. An enum is reported the same way as `text`.

A lifecycle column is not generated, stores one timestamp, and has a name
that is `<verb>_at` or ends with `_<verb>_at` for a verb in `lifecycleVerbs`.
The type is `timestamp` or `timestamptz`, optionally with a precision and
`with time zone` or `without time zone`. A domain over a scalar timestamp also counts.
For example, after `CREATE DOMAIN public.event_time AS timestamptz`,
`sent_at public.event_time` counts for `sent`. A domain over `text` or
`timestamp[]` and an array of timestamp domains do not count.
A name such as `timestamp_status`
does not count. Array types such as `timestamp[]` do not count, and neither does
a generated projection of `status`. `payment_failed_at` counts for `failed`.
`resent_at` does not count for `sent`. A `date` column does not count.
`created_at` and `updated_at` count only when those verbs are configured.
The rule excludes array-valued status columns, including domains over `text[]`.

A table matches when it has a stored status column and at least
`minLifecycleColumns` lifecycle columns. The finding is `table:<name>` and
names the first stored status column in ordinal order, then the lifecycle
columns in ordinal order. A generated `status` beside a stored `state` names
`state`. A generated status alone passes.

## Options and defaults

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements). `statusColumns` is required and has no
default; an empty list, an empty string, or a duplicate name is an error.
`lifecycleVerbs` defaults to `[]`, which reports nothing. An empty string or
a duplicate verb is an error. `minLifecycleColumns` defaults to `2`; a value
below `1` is an error. `allow` defaults to `[]`.
`include`, `exclude`, and `projects` filter the defining migration paths.
They also select the saved catalog path itself: an excluded
`schemaCatalogPath` is not loaded, so without a migration scope a filter
such as `include: ['db/migrations/**']` with a catalog at `db/schema.json`
yields no findings. See
[catalog path filters](../docs/postgres-facts/generated-schema-catalogs.md).
A non-empty rule `message` replaces the finding text and keeps the
`table:<name>` locator.

## Valid example

`invoices.status` is `GENERATED ALWAYS AS (...) STORED` beside `sent_at` and
`paid_at`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "invoices": {
      "columns": {
        "status": {
          "dataType": "text",
          "generated": "stored"
        },
        "sent_at": {
          "dataType": "timestamp with time zone"
        },
        "paid_at": {
          "dataType": "timestamp with time zone"
        }
      }
    }
  }
}
```

This `invoices` row has a stored status and only one configured lifecycle
timestamp, below `minLifecycleColumns`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "invoices": {
      "columns": {
        "status": { "dataType": "text" },
        "sent_at": { "dataType": "timestamp with time zone" }
      }
    }
  }
}
```

`receipts` has `sent_at` and `paid_at`, but no status column.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "receipts": {
      "columns": {
        "sent_at": { "dataType": "timestamp with time zone" },
        "paid_at": { "dataType": "timestamp with time zone" }
      }
    }
  }
}
```

`orders.created_at` and `orders.updated_at` are not configured lifecycle
verbs, so they do not match this rule.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "status": { "dataType": "text" },
        "created_at": { "dataType": "timestamp with time zone" },
        "updated_at": { "dataType": "timestamp with time zone" }
      }
    }
  }
}
```

## Counterexample

`deliveries` stores `state text` next to `sent_at` and `failed_at`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "deliveries": {
      "columns": {
        "state": {
          "dataType": "text"
        },
        "sent_at": {
          "dataType": "timestamp with time zone"
        },
        "failed_at": {
          "dataType": "timestamp with time zone"
        }
      }
    }
  }
}
```

`payments` stores `status payment_statuses` next to `paid_at` and
`payment_failed_at`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "payments": {
      "columns": {
        "status": { "dataType": "payment_statuses" },
        "paid_at": { "dataType": "timestamp with time zone" },
        "payment_failed_at": { "dataType": "timestamp with time zone" }
      }
    }
  },
  "enums": {
    "payment_statuses": { "values": ["pending", "paid", "failed"] }
  }
}
```

## Fix

If every row reaches a final state, make status
`GENERATED ALWAYS AS (...) STORED` from the timestamps. If rows return to
earlier states, record each attempt or change in a history table and read
the current state from the latest row.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. The rule reads the schema produced by migration replay.

### Unanalyzable inputs

When replay leaves facts unknown, the rule skips the checks that depend on them and reports a warning. A saved catalog or live connection can supply those facts.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-status-with-lifecycle-timestamps` or
`-- no-mistakes-disable-next-line postgres-status-with-lifecycle-timestamps`. A file-level directive
suppresses findings anchored to that migration.

For an intentional exception, add an entry under the rule's `options.allow`:

```yaml
allow:
  - object: table:payment_intents
    reason: status mirrors the payment provider's state machine
```

Snapshot JSON cannot carry `no-mistakes-disable` comments. Suppress every
finding for a table with `allow: [{object, reason}]`, where `object` is
`table:<name>` and `reason` is non-empty. An entry that matches nothing is a
stale allow entry.

## Related rules

`postgres-table-shape` checks a named table concept's columns and keys.
This rule looks only for a stored status column sitting beside lifecycle
timestamps in the same schema catalog.

Unused exception reporting uses the shared `unused-allow-entry` diagnostic
and `reportUnusedAllowEntries` policy. An entry counts as used only when it
suppresses or justifies a finding in the checked input. Entries outside the
checked scope stay silent; uncertain or partial evidence cannot prove an entry
unused. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).
