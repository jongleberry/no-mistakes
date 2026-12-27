# `postgres-fk-index`

<!-- cspell:ignore dbmate -->

Migration replay skips rollback SQL until the next Up marker or the end of
the file. It recognizes Goose (`-- +goose Down`), dbmate (`-- migrate:down`),
sql-migrate (`-- +migrate Down`) and node-pg-migrate (`-- down migration`).
A table dropped in Up stays dropped even if Down recreates it. A foreign key
added only in Down needs no index in the deployed schema. A foreign key in Up
now reports a missing index if its only covering index is created in Down.

## Why and when

Use this rule when parent deletes or restrictive updates must not scan every
child row to find references.

## What it catches/requires

Each foreign-key leading column must have a usable btree or hash index. The
rule accepts primary/unique keys and the narrowly safe `IS NOT NULL` partial
index shape, but not GIN, GiST, BRIN, or unrelated predicates.

The rule judges the schema that is left after every selected migration has run,
because that is the schema PostgreSQL searches. It follows later `DROP` and
`RENAME` statements: a foreign key whose only index a later migration drops is a
finding at that `DROP INDEX`, and a table, column or foreign key that a later
migration drops is not a finding. The rollback of a migration, such as the part
after `-- migrate:down` or a `.undo.sql` file, is no step: a deployed database
never runs it. The rule answers from the order only when it followed the statement
that removed the index or the key. In every other case, such as files that sort
before the table they change, any matching index in the selected files counts.

Some statements change an index without taking it away: a rename, `SET`,
`ATTACH PARTITION`, `COMMENT ON INDEX`, or an `EXCLUDE` constraint on the same
table. A `DO` block that renames every index of a partition tree with
`EXECUTE format('ALTER INDEX %s RENAME TO %I', ...)` therefore leaves every
foreign key judged, although nobody can read the names. So does the rename of an
index that no migration creates. The rule is only unsure about a later drop that
may mean a renamed index. When the block also runs a text that the rule cannot
read, that text may drop an index, so the rule does not vouch for the keys.

An index also counts when it is created after a rename under the new column
name, or when a partition inherits it from its parent. An `allowedColumns` entry
for such a foreign key excuses nothing any more, so it is reported as stale.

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-fk-index.md).
