# `postgres-column-check-constraints`

## Why and when

Require a validated CHECK proof for configured integer columns. This keeps values
that represent non-negative quantities from becoming negative through another
writer or a migration. The rule reads validated constraints replayed from configured migration SQL;
a saved catalog or live connection can supply facts that replay leaves unknown. It does not infer column conventions. Stored function
bodies are not inputs to this catalog-only rule and cannot produce schema SQL
parse advisories.

## Valid example

The schema permits NULL and enforces a non-negative bound for non-null values.
Its catalog records nullable disjunctions and a stronger bound:

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "metrics": {
      "columns": {
        "item_count": { "dataType": "integer" },
        "paired_count": { "dataType": "integer" },
        "strong_count": { "dataType": "integer" },
        "other": { "dataType": "integer" }
      },
      "checkConstraints": {
        "metrics_count_non_negative": {
          "definition": "CHECK ((item_count IS NULL) OR (item_count >= 0))",
          "validated": true
        },
        "metrics_paired_non_negative": {
          "definition": "CHECK (((other IS NULL) AND (paired_count IS NULL)) OR ((other IS NOT NULL) AND (paired_count IS NOT NULL) AND (paired_count >= 0)))",
          "validated": true
        },
        "metrics_strong_non_negative": {
          "definition": "CHECK (strong_count > 1)",
          "validated": true
        }
      }
    }
  }
}
```

The proof can be `column >= 0`, `0 <= column`, or `column > -1`.
Stronger literal integer bounds, reversed comparisons, and equality to a
non-negative integer also prove the requirement.
Parentheses, integer casts on constant bounds (such as the catalog spelling
`'-1'::integer`), and conjunctions containing a proof are accepted. Only validated
constraints count; `NOT VALID` does not establish the invariant for existing rows.
Non-enforced constraints do not count.
Nullable columns remain nullable: this rule proves a lower bound for non-null
values and does not require `NOT NULL`.

A disjunction proves the requirement when every branch either proves the same
column's non-negative bound or implies that column is NULL. Both nullable
forms in the catalog example above therefore pass, as does `CHECK (strong_count > 1)`.

Proofs combine by union across `AND` and intersection across `OR`, separately
for each column. `column IS NULL` also satisfies this non-null lower-bound
requirement by permitting only NULL. PostgreSQL accepts a CHECK whose result is
TRUE or UNKNOWN, so a proof must make the check FALSE for a negative, non-null
column value. An unrelated nullable condition or `OR NULL` does not establish
that proof.

## What it requires

Each selected integer column needs a validated non-negative CHECK proof.

## Counterexample

The schema's `CHECK (item_count >= 0 OR archived)` permits negative counts
when `archived` is true. The catalog preserves that conditional check:

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "metrics": {
      "columns": {
        "item_count": { "dataType": "integer" },
        "archived": { "dataType": "boolean" }
      },
      "checkConstraints": {
        "metrics_conditional_count": {
          "definition": "CHECK (item_count >= 0 OR archived)",
          "validated": true
        }
      }
    }
  }
}
```

A disjunct that permits a negative value, such as
`CHECK ((item_count >= 0) OR (other > 0))`, cannot prove the required bound.
Negation, transformed columns, and checks on another column remain unsupported
proofs. Unsupported expressions conservatively leave the proof missing.
Findings identify `table.column` and the required `column >= 0` proof.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-column-check-constraints.md).
