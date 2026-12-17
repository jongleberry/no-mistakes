<!-- cspell:ignore nonnulls -->

# `postgres-polymorphic-target`

## Why and when

Flag tables that model a polymorphic relation as a `<x>_type` and `<x>_id`
column pair without a foreign key on the identifier column. PostgreSQL cannot
enforce that an untyped `<x>_id` points at an existing row in the table named
by `<x>_type`, so orphaned references and cross-type mismatches slip past the
schema.

This rule reads schema facts prepared from configured migration SQL and an
optional saved catalog or live database supplement. Stored function bodies are
not inputs to this check. See the
[schema supplement guide](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for input selection and skip behavior.

## Valid example

A pair whose identifier column participates in a foreign key (single-column or
composite), or a `_type` column with no matching `_id` column, is not reported:

```sql
CREATE TABLE links (
  id uuid,
  target_type text,
  target_id uuid
);

CREATE TABLE posts (
  id uuid,
  article_type text,
  author_id uuid
);

CREATE TABLE widgets (
  id uuid
);

ALTER TABLE widgets ADD UNIQUE (id);
ALTER TABLE links ADD CONSTRAINT links_target_id_fkey FOREIGN KEY (target_id) REFERENCES widgets (id) ON DELETE CASCADE;
```

## What it requires

For each logical table in the replayed schema, whenever a column `<x><typeSuffix>`
(with nonempty prefix `<x>`) has a sibling column `<x><idSuffix>`, the
identifier column `<x><idSuffix>` must belong to a foreign key on that table
unless the pair is explicitly allowed or suppressed.

## Counterexample

`comments` stores `target_type` and `target_id` without a foreign key on
`target_id`:

```sql
CREATE TABLE comments (
  id uuid,
  target_type text,
  target_id uuid
);
```

A foreign key only on `target_type` (for example referencing a lookup table of
type names) does not satisfy the rule because `target_id` still has no foreign
key. Findings are reported at `table:<name>` at the table's defining migration line when replay supplies its location and
name both columns.

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-polymorphic-target.md).
