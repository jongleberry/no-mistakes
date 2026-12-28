# `postgres-conflict-ordering`

The rule checks SQL files selected by `sqlInclude` and embedded SQL in
JavaScript and TypeScript. At maximum effort it also checks Rust calls
through configured SQLx executors.

## Why and when

Enable this for production writers that can insert several rows per statement
and may run concurrently, especially queue consumers, retry paths, and
backfills. It complements replay safety: `ON CONFLICT` can avoid duplicate rows
while still deadlocking if concurrent statements acquire the same index locks
in incompatible orders.

An explicit `INSERT INTO pg_temp.candidates` targets a session-private table.
Its unique keys cannot contend across sessions, so the rule skips that insert
even when the catalog lacks the temporary index. An unqualified `candidates`
can resolve to a shared table and still needs an ordering proof.

A `deadlock-safe` comment explains one executor call, or in TypeScript the SQL
of the one statement below it. The person who writes a builder knows why its
order is safe, so the reason can stay with the SQL. Nearby calls and other
builders still need their own ordering proof, even on the same line or in a
nested function.

## What it catches

See [details](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-conflict-ordering-proof.md). Sources that provably yield at most
one row need no `ORDER BY`, including inner/cross joins where top-level `AND` equalities
in `WHERE` and `ON` pin every column of a catalog unique key on every joined table (see
[single-row sources](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-conflict-ordering-proof.md#single-row-sources-and-constant-keys));
outer joins, `OR` predicates, non-unique join columns, and partly pinned keys stay
multi-row. The same proof follows CTEs without recursion. For example,
`UPDATE orders SET updated_at = now() WHERE id = $1 RETURNING id` yields at most
one row when `id` is the primary key. Filtering on a non-unique `customer_id`
can return several orders. An `UPDATE ... FROM` or `DELETE ... USING` can match
several input rows per target, but returns each modified target only once.

Default-on finding changes are
separate from the opt-in SQL verdict ledger and are listed in
[the migration note](../migrations/postgres-conflict-ordering-findings.md).

An `INSERT ... SELECT unnest(enum_range(...)) ON CONFLICT DO NOTHING` can
produce several rows. Its omitted conflict target violates this rule even when
the current catalog lists just one unique key. The finding establishes the
policy violation; it does not establish that a deadlock occurred. On the SQL
verdict ledger, that targetless clause stays a violation when a trailing
interpolation leaves an opaque tail. An order finding in the same situation
still abstains. See [SQL verdicts](../postgres-sql-verdicts.md).

A plain `SELECT *` (or matching `alias.*`) over a single `unnest(...)` of
one-dimensional scalar arrays expands to those argument positions, with or
without a column alias list, so `ORDER BY 1, 2, 3` is checked against the
catalog key order like explicit columns. Wrong or missing orders and mismatched
target column counts remain ordinary findings. Any other wildcard (joins,
additional sources, plain tables, multi-dimensional, untyped, or custom-type
arrays, extra ordinal-number columns, or alias mismatches) cannot be mapped and is
reported through `unanalyzableSql` instead of as an ordinary violation.

## Valid example

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "rss_feed_item_categories": {
      "indexes": {
        "idx_rss_feed_item_categories__item_category_lower": {
          "accessMethod": "btree",
          "unique": true,
          "primary": false,
          "constraintBacked": false,
          "valid": true,
          "ready": true,
          "keys": [
            {
              "expression": "rss_feed_item_id",
              "descending": false,
              "nullsFirst": false
            },
            {
              "expression": "lower(category_text)",
              "descending": false,
              "nullsFirst": false
            }
          ],
          "includedColumns": [],
          "predicate": null
        }
      }
    }
  }
}
```

```sql
-- backend/queries/upsert.sql
INSERT INTO rss_feed_item_categories (rss_feed_item_id, category_text)
SELECT input.rss_feed_item_id, input.category_text
FROM unnest($1::uuid[], $2::text[]) AS input(rss_feed_item_id, category_text)
ORDER BY input.rss_feed_item_id, lower(input.category_text), input.category_text
ON CONFLICT (rss_feed_item_id, (lower(category_text))) DO NOTHING;
```

Here the catalog's unique index begins with `rss_feed_item_id` and then
`lower(category_text)`. The final `category_text` tie-breaker is allowed after
the required key prefix.

## Counterexample

This target identifies the same unique-key set but reverses the lock order:

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "edges": {
      "indexes": {
        "edges_unique": {
          "accessMethod": "btree",
          "unique": true,
          "primary": false,
          "constraintBacked": false,
          "valid": true,
          "ready": true,
          "keys": [
            {
              "expression": "left_id",
              "descending": false,
              "nullsFirst": false
            },
            {
              "expression": "right_id",
              "descending": false,
              "nullsFirst": false
            }
          ],
          "includedColumns": [],
          "predicate": null
        }
      }
    }
  }
}
```

```sql
-- backend/queries/upsert.sql
INSERT INTO edges (left_id, right_id)
SELECT input.left_id, input.right_id
FROM unnest($1::uuid[], $2::uuid[]) AS input(left_id, right_id)
ORDER BY input.left_id, input.right_id
ON CONFLICT (right_id, left_id) DO NOTHING;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-conflict-ordering.md).

For configured Rust SQLx calls, the rule pairs each conflict target with the
statement from the same call and variant. An unrelated call between inserts
cannot supply the ordering proof.
