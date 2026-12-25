# `postgres-constraint-validate`

## Why and when

Use this rule for phased PostgreSQL migrations where a constraint is first
installed without scanning old rows and must later become fully validated.

## What it catches/requires

Every named `NOT VALID` constraint add in the included SQL must have a matching
`VALIDATE CONSTRAINT`, unless a later migration drops the constraint, its column
or its table. A validate for a missing add is also suspicious.

The rule judges the schema that is left after every selected migration has run.
A constraint that is dropped and added again `NOT VALID` needs a validate after
the second add. A rename does not separate the two statements. The rollback of a
migration, such as the part after `-- migrate:down` or a `.undo.sql` file, is no
step: a deployed database never runs it. A `VALIDATE CONSTRAINT` there does not
count for an add that a deployment runs. A constraint counts as gone only when
the rule followed the very statement that removed it from its table. In every
other case, such as files that sort before the table they change, the add needs
its validate. Renaming an index or adding an `EXCLUDE` constraint validates
nothing, so a migration that does this leaves every other constraint judged.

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
