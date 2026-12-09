<!-- cspell:ignore nonnulls -->

# `postgres-polymorphic-target`

## Why and when

Flag tables that model a polymorphic relation as a `<x>_type` and `<x>_id`
column pair without a foreign key on the identifier column. PostgreSQL cannot
enforce that an untyped `<x>_id` points at an existing row in the table named
by `<x>_type`, so orphaned references and cross-type mismatches slip past the
schema.

This rule reads schema facts prepared from configured migration SQL and an
optional saved catalog or live database supplement. Stored function bodies are
not inputs to this check. See the
[schema supplement guide](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for input selection and skip behavior.

## Valid example

A pair whose identifier column participates in a foreign key (single-column or
composite), or a `_type` column with no matching `_id` column, is not reported:

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "links": {
      "columns": {
        "id": { "dataType": "uuid", "ordinalPosition": 1 },
        "target_type": { "dataType": "text", "ordinalPosition": 2 },
        "target_id": { "dataType": "uuid", "ordinalPosition": 3 }
      },
      "foreignKeys": {
        "links_target_id_fkey": {
          "columns": ["target_id"],
          "referencedTable": "widgets",
          "referencedColumns": ["id"],
          "onDelete": "cascade",
          "onUpdate": "no action",
          "validated": true
        }
      }
    },
    "posts": {
      "columns": {
        "id": { "dataType": "uuid", "ordinalPosition": 1 },
        "article_type": { "dataType": "text", "ordinalPosition": 2 },
        "author_id": { "dataType": "uuid", "ordinalPosition": 3 }
      }
    }
  }
}
```

## What it requires

For each logical table in the catalog, whenever a column `<x><typeSuffix>`
(with nonempty prefix `<x>`) has a sibling column `<x><idSuffix>`, the
identifier column `<x><idSuffix>` must belong to a foreign key on that table
unless the pair is explicitly allowed or suppressed.

## Counterexample

`comments` stores `target_type` and `target_id` without a foreign key on
`target_id`:

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "comments": {
      "columns": {
        "id": { "dataType": "uuid", "ordinalPosition": 1 },
        "target_type": { "dataType": "text", "ordinalPosition": 2 },
        "target_id": { "dataType": "uuid", "ordinalPosition": 3 }
      }
    }
  }
}
```

A foreign key only on `target_type` (for example referencing a lookup table of
type names) does not satisfy the rule because `target_id` still has no foreign
key. Findings are reported at `table:<name>` on the table's catalog line and
name both columns.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-polymorphic-target.md).
