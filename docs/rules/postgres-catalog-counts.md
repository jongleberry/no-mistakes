# `postgres-catalog-counts`

## Why and when

Use a checked-in baseline to review changes in catalog counts. Configure which
shapes to count. Keep the baseline under the ownership policy for schema changes.

## What it catches

The rule counts objects in schema evidence replayed from configured migration SQL; when migration evidence is absent or incomplete, a saved catalog or live connection can supply the missing facts.

## Valid example

The baseline JSON
maps shape names to arrays of unique object keys. A shape absent from the
baseline has a count of zero. If a key remains for a shape you removed or
renamed, restore the configured shape or have the baseline owners review
removing its entry.

```jsonc
// db/catalog-counts.json
{
  "leaseTables": ["notification_jobs"],
  "cursorTables": ["search_cursors"]
}
```

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "notification_jobs": {
      "columns": {
        "lease_token": { "dataType": "uuid" },
        "lease_expires_at": { "dataType": "timestamp with time zone" }
      }
    },
    "search_cursors": { "columns": { "id": { "dataType": "uuid" } } }
  }
}
```

## Counterexample
If a migration adds another lease table, the rule reports the increased count
and the added object keys. Consolidate or remove the new object, or have the
baseline owners review the increase. If the count decreases, replace the
shape’s baseline array with the current matching object keys, including any
new keys that replaced old ones. An equal count passes, including same-count
replacements.

This baseline has no cursor tables, but the catalog contains `search_cursors`.

```jsonc
// db/catalog-counts.json
{}
```

```jsonc
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "search_cursors": { "columns": { "id": { "dataType": "uuid" } } }
  }
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-catalog-counts.md).
