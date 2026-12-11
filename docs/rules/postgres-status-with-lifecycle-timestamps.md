# `postgres-status-with-lifecycle-timestamps`

## Why and when

`status = 'sent'` with `sent_at IS NULL` means two writers disagreed. A
generated column, or an append-only history table when rows return to earlier
states, keeps one source of truth.

## What it catches/requires

The rule reads table columns replayed from configured migration SQL, including `generated`
and `data_type`; a saved catalog or live connection can supply facts that replay leaves unknown. A stored status column is a column named in `statusColumns`
whose `generated` is not set. An enum is reported the same way as `text`.

A lifecycle column is not generated, stores one timestamp, and has a name
that is `<verb>_at` or ends with `_<verb>_at` for a verb in `lifecycleVerbs`.
The type is `timestamp` or `timestamptz`, optionally with a precision and
`with time zone` or `without time zone`. A name such as `timestamp_status`
does not count. Array types such as `timestamp[]` do not count, and neither does
a generated projection of `status`. `payment_failed_at` counts for `failed`.
`resent_at` does not count for `sent`. A `date` column does not count.
`created_at` and `updated_at` count only when those verbs are configured.
An array-valued status column, such as `text[]`, is not a stored status.

A table matches when it has a stored status column and at least
`minLifecycleColumns` lifecycle columns. The finding is `table:<name>` and
names the first stored status column in ordinal order, then the lifecycle
columns in ordinal order. A generated `status` beside a stored `state` names
`state`. A generated status alone passes.

When unresolved type evidence prevents identifying a stored status beside
enough lifecycle timestamps, the rule warns. A resolved stored status still
produces a finding.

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-status-with-lifecycle-timestamps.md).
