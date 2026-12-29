# `postgres-no-add-column`

## Why and when

`ADD FOREIGN KEY`, `ADD CHECK`, `ADD CONSTRAINT`, and identity generation on an
existing column are not column additions. Comments containing `add` are ignored.

Use this rule when schema shape must be established in the original table
definition rather than widened by a later migration.

## What it catches/requires

The rule skips recognized rollback sections. Each remaining
`ALTER TABLE ... ADD COLUMN` in scope must match one complete
`allowedMigrations` entry. Stale allowlist entries also fail.

## Valid example

```sql
-- db/migrations/001.sql
CREATE TABLE posts (
  id uuid PRIMARY KEY,
  status text NOT NULL DEFAULT 'draft'
);
```

## Counterexample

```sql
-- db/migrations/001.sql
ALTER TABLE posts ADD COLUMN status text;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-no-add-column.md).
