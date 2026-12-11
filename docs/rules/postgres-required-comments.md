# `postgres-required-comments`

## Why and when

A schema comment is the documentation that travels with the database. It shows
up in psql, in generated types, and in AI tooling. Without a check, new tables
and views land with no `COMMENT ON`.

## What it catches/requires

The rule reads comments replayed from configured migration SQL; a saved catalog or live connection can supply facts that replay leaves unknown. A comment is missing when it
is absent or when its trimmed length is below `minLength`. Whitespace alone
counts as missing. `table` includes partitioned tables, and a column comment
recorded on the partitioned parent counts.

- `table:<name>`: `table has no COMMENT ON TABLE`, or
  `table comment is shorter than <minLength> characters`. The finding also
  says to add `COMMENT ON` with at least `minLength` characters.
- `column:<table>.<column>`: `column has no COMMENT ON COLUMN`, or
  `column comment is shorter than <minLength> characters`.
- `view:<name>`: `view has no COMMENT ON VIEW`, or
  `view comment is shorter than <minLength> characters`.
- `materialized-view:<name>`: `materialized view has no COMMENT ON MATERIALIZED VIEW`,
  or `materialized view comment is shorter than <minLength> characters`.

When `column` is selected, an empty `columnNamePatterns` list checks every
column. Otherwise a column is checked only when its name matches one pattern.
`exemptColumnNamePatterns` is applied after that and skips the column even
when a pattern selected it.

Migration replay defers a selected column's missing-comment check and warns
when both the column type and comment evidence are unresolved. A recorded
comment, an explicit comment removal, or a compatible catalog observation
provides comment evidence.

## Valid example

`COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment'`.
The same snapshot also documents `orders.display_name`, a regular view, and a
materialized view.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "comment": "One row per checkout; immutable after payment",
      "columns": {
        "display_name": {
          "dataType": "text",
          "comment": "Customer visible display name"
        }
      }
    }
  },
  "views": {
    "active_orders": {
      "definition": "SELECT id FROM orders WHERE active",
      "comment": "Orders that can still be changed"
    },
    "daily_order_totals": {
      "materialized": true,
      "definition": "SELECT count(*) FROM orders",
      "comment": "Daily count of all orders"
    }
  }
}
```

## Counterexample

`orders` has no comment. The other three independent examples omit a selected
column, view, or materialized-view comment while keeping unrelated objects
commented.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": { "id": { "dataType": "uuid" } }
    }
  }
}
```

`orders.display_name` has no column comment.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "comment": "One row per checkout; immutable after payment",
      "columns": {
        "id": { "dataType": "uuid" },
        "display_name": { "dataType": "text" }
      }
    }
  }
}
```

`active_orders` has no view comment.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "comment": "One row per checkout; immutable after payment",
      "columns": { "id": { "dataType": "uuid" } }
    }
  },
  "views": {
    "active_orders": { "definition": "SELECT id FROM orders" }
  }
}
```

`daily_order_totals` has no materialized-view comment.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "comment": "One row per checkout; immutable after payment",
      "columns": { "id": { "dataType": "uuid" } }
    }
  },
  "views": {
    "daily_order_totals": {
      "materialized": true,
      "definition": "SELECT count(*) FROM orders"
    }
  }
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-required-comments.md).
