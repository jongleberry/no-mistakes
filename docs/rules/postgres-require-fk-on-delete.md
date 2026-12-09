# `postgres-require-fk-on-delete`

## Why and when

`MATCH FULL` may precede an explicit `ON DELETE` action. The rule checks each
foreign key against its own action and reports its own source statement.

Use this rule when every foreign-key delete behavior should be an explicit
review decision rather than PostgreSQL's implicit `NO ACTION` default.

## What it catches/requires

Included foreign keys must specify one of `RESTRICT`, `CASCADE`, `SET NULL`, or
`SET DEFAULT`; omitted actions and explicit `NO ACTION` are findings.

## Valid example

```sql
-- db/migrations/001.sql
ALTER TABLE children ADD CONSTRAINT fk_children_parent
  FOREIGN KEY (parent_id) REFERENCES parents(id) ON DELETE CASCADE;
```

## Counterexample

```sql
-- db/migrations/001.sql
CREATE TABLE children (
  parent_id uuid REFERENCES parents(id)
);
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-require-fk-on-delete.md).
