# `postgres-require-named-constraints`

## Why and when

Named `ADD CONSTRAINT` statements and comment text do not trigger this rule.

Use this rule for migrations that may need phased validation or future schema
maintenance by name.

## What it catches/requires

`ALTER TABLE ... ADD FOREIGN KEY` and `ADD CHECK` statements must name their
constraints. Inline `CREATE TABLE` constraints and unnamed unique/primary-key
adds are intentionally outside the finding set.

## Valid example

```sql
-- db/migrations/001.sql
ALTER TABLE children ADD CONSTRAINT fk_children_parent
  FOREIGN KEY (parent_id) REFERENCES parents(id);
```

## Counterexample

```sql
-- db/migrations/001.sql
ALTER TABLE children ADD CHECK (parent_id IS NOT NULL);
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-require-named-constraints.md).
