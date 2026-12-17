# `postgres-fk-index`

## Why and when

Use this rule when parent deletes or restrictive updates must not scan every
child row to find references.

## What it catches/requires

Each foreign-key leading column must have a usable btree or hash index. The
rule accepts primary/unique keys and the narrowly safe `IS NOT NULL` partial
index shape, but not GIN, GiST, BRIN, or unrelated predicates.

## Valid example

```sql
-- db/migrations/001.sql
CREATE INDEX comments_post_id_idx ON comments (post_id);
ALTER TABLE comments ADD CONSTRAINT fk_comments_post
  FOREIGN KEY (post_id) REFERENCES posts(id);
```

## Counterexample

```sql
-- db/migrations/001.sql
ALTER TABLE comments ADD FOREIGN KEY (post_id) REFERENCES posts(id);
```

No index leads with `comments.post_id`.

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-fk-index.md).
