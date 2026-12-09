# `postgres-column-requires-trigger`

## Why and when

Use this when a column such as `updated_at` is only correct if a trigger writes
it. A new table can add the column and forget the trigger, an immutable table
can keep a meaningless column, or a trigger can survive after the column is
dropped and fail at runtime.

## What it catches/requires

For every table or partitioned table, each requirement is checked against the
replayed schema.

- If the table has `column`, at least one trigger must match `function`
  (unqualified), `timing`, `events` (a subset), and `forEachRow`.
- When `allowColumnList` is false, `UPDATE OF a, b` does not count as covering
  `update`. If that trigger is the only candidate, the finding names it.
- If a trigger executes `function` and the table has no `column`, that leftover
  trigger is reported too. It is not leftover when another requirement's column
  is present and that same trigger satisfies the other requirement.
- `BEFORE INSERT OR UPDATE` satisfies `events: [update]`. A schema qualifier on
  the function is ignored. Periods inside a quoted identifier stay part of the
  name. The function body is not checked.
- A trigger with a `WHEN` clause does not count as coverage. `TRUNCATE` is only
  valid with `forEachRow: false`.

Findings use the object ref `table:<name>`.

## Valid example

`orders` has `updated_at` and
`CREATE TRIGGER trigger_orders_touch BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION fn_touch_updated_at()`.
`order_events` has neither the column nor the trigger.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "updated_at": {
          "dataType": "timestamp with time zone"
        }
      },
      "triggers": {
        "trigger_orders_touch": {
          "definition": "CREATE TRIGGER trigger_orders_touch BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION fn_touch_updated_at()"
        }
      }
    },
    "order_events": {
      "columns": {
        "id": {
          "dataType": "uuid"
        }
      }
    }
  }
}
```

## Counterexample

`orders` has `updated_at` and no `BEFORE UPDATE FOR EACH ROW` trigger executing
`fn_touch_updated_at()`. A trigger that only runs `BEFORE UPDATE OF status` is
also reported when it is the only candidate.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "updated_at": {
          "dataType": "timestamp with time zone"
        }
      }
    }
  }
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-column-requires-trigger.md).
