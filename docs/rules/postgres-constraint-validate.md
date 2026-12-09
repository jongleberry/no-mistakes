# `postgres-constraint-validate`

## Why and when

Use this rule for phased PostgreSQL migrations where a constraint is first
installed without scanning old rows and must later become fully validated.

## What it catches/requires

Every named `NOT VALID` constraint add in the included SQL must have a matching
`VALIDATE CONSTRAINT`; a validate for a missing add is also suspicious.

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
