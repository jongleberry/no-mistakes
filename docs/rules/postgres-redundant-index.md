# `postgres-redundant-index`

## Why and when

Use this rule during schema review to remove duplicate write and maintenance
cost from indexes that add no lookup power.

## What it catches/requires

A live btree index is redundant when its keys are a strict prefix of another
btree index on the same table with the same predicate and compatible includes.
Unique shorter indexes remain meaningful and are not flagged.

## Valid example

```sql
CREATE INDEX events_topic_created_idx ON events (topic_id, created_at);
```

## Counterexample

```sql
CREATE INDEX events_topic_idx ON events (topic_id);
CREATE INDEX events_topic_created_idx ON events (topic_id, created_at);
```

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-redundant-index.md).
