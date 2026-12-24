# `postgres-constraint-validate`

## Why and when

Use this rule for phased PostgreSQL migrations where a constraint is first
installed without scanning old rows and must later become fully validated.

## What it catches/requires

Every named `NOT VALID` constraint add in the included SQL must have a matching
`VALIDATE CONSTRAINT`; a validate for a missing add is also suspicious.

The rule judges the schema that is left after every selected migration has run.
A constraint that is dropped and added again `NOT VALID` needs a validate after
the second add, and a constraint or table that a later migration drops needs
none. A rename does not separate the two statements, and a rollback in the same
migration does not remove the constraint. A constraint counts as gone only when
the rule followed the very statement that removed it from its table. In every
other case, such as files that sort before the table they change, the add needs
its validate.

## Valid example

```sql
-- db/migrations/001.sql
ALTER TABLE comments ADD CONSTRAINT comments_body_check
  CHECK (body <> '') NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_body_check;
```

## Counterexample

```sql
-- db/migrations/001.sql
ALTER TABLE comments ADD CONSTRAINT comments_body_check
  CHECK (body <> '') NOT VALID;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-constraint-validate.md).
