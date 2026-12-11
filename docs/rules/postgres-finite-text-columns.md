# `postgres-finite-text-columns`

## Why and when

A `status text` column with `CHECK (status IN ('draft', 'sent', 'paid'))`
hides the value set from type generators, and the same list gets copied onto
every table that needs it. A `status text` column with no constraint accepts
any string. Use this rule when the snapshot should say which text columns are
already a closed set, or which names usually are.

## What it catches/requires

The rule reads schema facts replayed from configured migration SQL; when migration evidence is absent or incomplete, a saved catalog or live connection can supply the missing facts.

A candidate is a column of a table or partitioned table, of a configured
`columnTypes` value, that is not the only column of a foreign key. A
composite foreign key does not remove the column. `skipGeneratedColumns`
skips columns whose `generated` field is set. Tables matching
`ignoreTablePatterns` are not checked.

When an unresolved type could make a column eligible for a finding, the
rule warns and leaves that column out of findings and peer groups.

A validated check pins a column when every `OR` branch pins it, or when an
`AND` has at least one pinning conjunct. `c = 'x'`, `'x' = c`, `c IN (...)`,
and `c = ANY (ARRAY[...])` pin string literals. `c IS NULL` pins an empty list
so a nullable `OR` can still succeed. A cast is peeled only when it is
lossless for text values, such as `text` or unbounded `varchar`; casts to a
fixed-width `char(n)` are not peeled because they can truncate values. Checks
that fail to parse, checks that are not validated, and other expressions do
not pin values and do not produce errors.

In snapshot JSON, a check with `"validated": false` is ignored. If older
snapshots omit `validated`, the catalog treats the check as validated.

For multiple conjuncts within one check, the first conjunct that pins the
column supplies the displayed values. Across independent validated checks,
the rule intersects the pinned sets. Values keep the order from the first
check by name, with SQL single quotes doubled in the message. Peer names are
indexed once and include only other candidate columns with the same value set;
single-column foreign keys and skipped generated columns are not peers. A
candidate that is not pinned can still match `namePatterns`. A column that is
both pinned and name-matched gets only the literal finding.

## Valid example

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "invoices": {
      "columns": { "status": { "dataType": "invoice_statuses" } }
    },
    "accounts": {
      "columns": { "display_name": { "dataType": "text" } }
    },
    "orders": {
      "columns": { "status": { "dataType": "text" } },
      "foreignKeys": {
        "orders_status_fkey": {
          "columns": ["status"],
          "referencedTable": "order_statuses",
          "referencedColumns": ["value"]
        }
      },
      "checkConstraints": {
        "orders_status_check": {
          "definition": "CHECK (status IN ('draft', 'sent', 'paid'))"
        }
      }
    },
    "order_statuses": {
      "columns": { "value": { "dataType": "text" } }
    }
  }
}
```

An enum column is not text. `display_name` does not match the name pattern
above. A column that is the only column of a foreign key is a lookup
reference already, even when a check also lists its values.
`orders.status` demonstrates that lookup exemption: it has both a CHECK list
and a sole-column foreign key to `order_statuses.value`.

## Counterexample

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "invoices": {
      "columns": { "status": { "dataType": "text" } },
      "checkConstraints": {
        "ck": {
          "definition": "CHECK ((status = ANY (ARRAY['draft'::text, 'sent'::text, 'paid'::text])))"
        }
      }
    }
  }
}
```

The finding text is:

`text column holds a fixed set of values ('draft', 'sent', 'paid') enforced by CHECK; use an enum type or a foreign key to a lookup table`

A `plan_type text` column with no check, when `namePatterns` includes that
pattern, reports:

`text column name matches (^|_)(status|state|kind|type|source|category|mode|channel)$, which marks a fixed set of values; use an enum type or a foreign key to a lookup table, or add an allow entry with a reason`

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-finite-text-columns.md).
