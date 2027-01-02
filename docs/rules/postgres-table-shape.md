# `postgres-table-shape`

## Why and when

Teams settle on one shape per concept: `_revisions` tables store `changes jsonb`
and reject updates, work queues share lease columns, and vote tables are one
table per target. Without a check, the next table is built a different way.

## What it catches/requires

The rule reads tables, columns, foreign keys, primary keys, triggers, and enum
names replayed from configured migration SQL; a saved catalog or live connection can supply facts that replay leaves unknown. Every table and partitioned table is checked
against every shape whose `tablePattern` matches. Set `matchColumns` to apply
the shape only when all listed column names already exist, `matchColumnPattern`
to apply when at least one column name matches a pattern (making its captures
available to required column names), `matchPrimaryKeyDefaultFunction` to apply
when a primary key column defaults to a call to that function, and
`storedColumnsOnly` to ignore generated columns (`STORED` or `VIRTUAL`) when
evaluating `matchColumns`, `matchColumnPattern`, and `forbiddenColumns`. A table
may match several shapes.

### Check declarations before replay

Source mode checks each explicit `CREATE TABLE` independently. For example,
a policy can forbid storing both a link kind and a key. This declaration
violates it even though the table disappears from the final schema.

```sql
CREATE TABLE parcels (
  link_kind text,
  link_key bigint
);
DROP TABLE parcels;
```

With the policy limited to stored values, a generated alias is exempt, as is
a query projection. The following declaration passes.

```sql
CREATE TABLE parcels (
  link_kind text,
  link_key bigint GENERATED ALWAYS AS (1) STORED
);
```

A policy can also require a companion for a matching column, limit its type,
or require a generated expression when a specific primary key member has a
particular default function. Findings point to the original declaration.
Later additions, renames and drops only affect the default catalog mode.

A declaration such as `CREATE TABLE child (paused boolean) INHERITS (base)`
cannot prove whether `resumed_on` is missing. Source mode reports that gap
even if the transaction rolls back. The same applies to copied columns
(`LIKE`), typed tables (`OF`) and a later `ALTER TABLE … INHERIT`.

Suppose either `resumed_on` or `cancelled_on` must be a timestamp.
An explicit `resumed_on text` alone cannot prove a violation when a parent
could supply `cancelled_on timestamp`. If the child declares both as text,
the check reports the violation. A name pattern always leaves room for
another copied or inherited match. A `PARTITION OF` child
introduces no independent columns, so the parent declaration covers it.

If a parent generates `fee_total` as `abs(delta)`, a child that repeats
`fee_total integer` in an `INHERITS` declaration keeps that expression.
Source mode leaves `generatedFrom` undecided for a matching type without a
local expression, default, identity or serial declaration. A type mismatch
still counts. With `LIKE`, a repeated
column would be an error, so a plain declaration cannot inherit generation.

With `reportWriteOnlyColumns` enabled, an unavailable migration view definition
produces a finding at the catalog path naming the view, including views outside
the rule's file scope. Write-only analysis needs those definitions to rule out
reads. The other table-shape checks still run.
These evidence findings keep their own text and name the missing views.
A matching saved catalog or live database can provide the unavailable
definition when its table and column reads agree with replay. After a guarded
`ALTER VIEW reporting.source RENAME TO source_v2`, a dependent view can read
either `reporting.source` or `reporting.source_v2` if the destination was free
or a preceding guarded drop could have freed it without dropping the dependent view.
Recovery through the new name requires matching column reads from each source.
A whole-row reference can follow the rename when no column shadows either name.
For example, PostgreSQL can export `to_json(source)` as `to_json(source_v2.*)`.
The explicit whole-row argument still identifies the view if a later migration
adds a column named `source_v2` to a joined table. A bare name then remains
ambiguous. A whole-row read does not count as a read of a same-named column
on another table.
A changed join source, a different `USING` column set or an ambiguous column
binding leaves an evidence gap.
For a single natural join between two known sources, replay uses the common
columns at view creation to verify the catalog’s explicit `USING` clause.
The catalog can qualify a merged key such as `id` as `i.id`.
Moving a view aside preserves its dependents. Dropping it with `CASCADE`
removes them.
A view that may have survived a cascade remains a write-only evidence gap
until a catalog establishes its absence or supplies a compatible definition.
The baseline tracks each unresolved view by its full catalog identity, so
quoted names such as `"first view: left"` and `"first view: right"` remain
distinct even when both findings share the same location. An older SQL
statement baseline still covers a single unresolved view. If several views
share that fingerprint, each needs review because the old entry cannot
identify which view it covered.
A view that reads only system relations outside the catalog projection
and makes no routine calls contributes no direct reads for same-named
application columns.

PostgreSQL stores a view's wildcard as the columns visible at creation.
A matching catalog can therefore establish the reads of `SELECT e.*` in a
join even after a column is added to `e`. An export that includes the later
column or reads it in a filter still leaves a gap. For an application table
such as `pg_jobs`, the original search path and a system inventory must also
rule out an earlier system table. A real collision such as `pg_class` cannot
be resolved to the application table on the strength of its columns alone.

For a two-table `NATURAL JOIN`, PostgreSQL can export a bare filter such as
`WHERE details IS NOT NULL` as `WHERE e.details IS NOT NULL`. If only
`events e` had `details` when the view was created, the two filters read the
same column. Adding `details` to `owners o` later cannot make an export
that reads `o.details` match. This applies to both `SELECT e.*` and an
explicit column list.

For system-only views, PostgreSQL can store `pg_catalog.text('on')` as
`'on'::text`. Both spellings represent the same literal conversion. A real
routine call such as `pg_catalog.text(true)` still counts as a call.

Use `commentReasonTokens` to require evidence in the table comment.
A matching table passes when its comment contains any configured token as a
case-sensitive, whitespace-delimited word. For example, `Owner: worker`
does not match the single token `owner:worker`, but `Batch owner:worker` does.
Use a reasoned `allow` entry for an intentional exception.

Here a table with both lease columns needs a comment such as
`COMMENT ON TABLE jobs IS 'owner:worker';`. A table with one lease column
is outside the first shape. A cursor table without a comment or matching
allow entry produces a finding.

A named required column must exist. Each mismatched property is its own
finding: type (case-insensitive), nullability, `generatedFrom`, a sole-column foreign key,
`ON DELETE`, and `references`. If several sole-column foreign keys exist, any
one that satisfies the foreign-key properties passes; otherwise the finding
uses the first key in name order. `references` compares unqualified table
names, ASCII case-insensitively. No foreign key produces only the not-a-foreign-key
finding.

`generatedFrom` requires the column to be generated (`STORED` or `VIRTUAL`) from
a single-argument call to the configured function on the configured column.
Comparison parses the SQL expression, so casts and parentheses do not affect
matching. An unparseable primary key default expression or generated expression
is reported as unanalyzable and never treated as a match or a pass.

A `names` required column passes when at least one of the listed column names
exists and satisfies every given property. When `matchColumnPattern` is set,
both `name` and `names` expand captures from `matchColumnPattern` (`$1`, `${1}`,
`${name}`, or `$name`, with `$$` for a literal `$`). Without
`matchColumnPattern`, `name` is treated as a literal column name (so identifiers
containing `$` keep their exact spelling). When several columns match
`matchColumnPattern`, each matching column's expanded requirement is checked.

A `namePattern` column passes when at least one column matches the pattern and
every given property. The same column may also satisfy a named requirement.
If a name-matching column meets the known properties but its type is unresolved,
the rule defers the patterned requirement and warns about incomplete evidence.
For a named column, the rule still checks known properties while deferring
its type requirement.
`foreignKey: false` rejects a sole-column foreign key; omitting it does not.
`foreignKey: false` with `references` or `onDelete` is a configuration error.
A missing match names `nullable: true` as `nullable`.
`forbiddenColumns` are exact names. `requiredTriggers` use
`CatalogTrigger::matches`, with the same defaults as
`postgres-column-requires-trigger` (`before`, `[update]`, `forEachRow: true`).
A `WHEN` clause or an `UPDATE OF` column list does not satisfy a table-wide
update trigger. `forEachRow: true` with `truncate` is a configuration error.

When `primaryKeyTypes` is non-empty, a missing primary key or an empty column
list is reported. Otherwise each key column, in key order, must have a listed
`data_type`. The word `enum` matches a catalog enum after dropping the schema
from both names. The rule defers an unresolved key column's type requirement
with a warning and checks the other key columns. An empty list leaves keys
unchecked.
`references` splits quoted identifiers before dropping the schema.
A blank entry in `references` is a configuration error.
A blank `type` is a configuration error.
`bannedTablePatterns` apply whether or not a shape matches.
`include`, `exclude`, and `projects` filter the finding’s source file.
A rule `message` is shown before the text of findings and keeps the finding’s source file and line. Stale allow-entry diagnostics show it too.

Findings use `table:<name>`. Shape texts start with `(shape <name>)`.
When count-ownership analysis encounters an unparseable regular view or a
recovered catalog view whose predicate or aggregate semantics differ from the
migration, it emits an unanalyzable advisory on that view carrying the
underlying parse or semantic-mismatch reason.

## Valid example

`order_revisions` has `id`, an `_id` foreign key, `revised_by_id` with
`ON DELETE SET NULL`, `changes jsonb NOT NULL`, and a
`BEFORE UPDATE OR DELETE` trigger executing `fn_reject_mutation()`. `orders`
matches no shape and no banned pattern. `article_votes` has `user_id uuid`
`NOT NULL` referencing `users` with `ON DELETE CASCADE`, plus `score smallint`
`NOT NULL`. `report_export_cursors` is keyed by the `report_types` enum.

```sql
CREATE TYPE report_types AS ENUM ('daily', 'monthly');

CREATE TABLE orders (
  id uuid NOT NULL
);

CREATE TABLE order_revisions (
  id uuid NOT NULL,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  changes jsonb NOT NULL
);

CREATE TABLE article_votes (
  user_id uuid NOT NULL,
  score smallint NOT NULL
);

CREATE TABLE report_export_cursors (
  report_type report_types,
  PRIMARY KEY (report_type)
);

CREATE TABLE users (
  id uuid
);

CREATE FUNCTION fn_reject_mutation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE orders ADD UNIQUE (id);
ALTER TABLE order_revisions ADD CONSTRAINT order_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE order_revisions ADD CONSTRAINT order_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE article_votes ADD CONSTRAINT article_votes_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;

CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON order_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
```

## Counterexample

`bad_revisions.changes` is nullable even though it uses `jsonb`; the other
revision requirements are present.

```sql
CREATE TABLE bad_revisions (
  id uuid NOT NULL,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  changes jsonb
);

CREATE TABLE orders (
  id uuid
);

CREATE TABLE users (
  id uuid
);

CREATE FUNCTION fn_reject_mutation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE orders ADD UNIQUE (id);
ALTER TABLE bad_revisions ADD CONSTRAINT bad_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE bad_revisions ADD CONSTRAINT bad_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;

CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON bad_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
```

`legacy_revisions.changes` uses `json` instead of `jsonb`; its nullability,
foreign keys, and trigger meet the other requirements.

```sql
CREATE TABLE legacy_revisions (
  id uuid NOT NULL,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  changes json NOT NULL
);

CREATE TABLE orders (
  id uuid
);

CREATE TABLE users (
  id uuid
);

CREATE FUNCTION fn_reject_mutation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE orders ADD UNIQUE (id);
ALTER TABLE legacy_revisions ADD CONSTRAINT legacy_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE legacy_revisions ADD CONSTRAINT legacy_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;

CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON legacy_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation();
```

`unprotected_revisions` has the required columns and foreign keys but no
reject trigger.

```sql
CREATE TABLE unprotected_revisions (
  id uuid NOT NULL,
  order_id uuid NOT NULL,
  revised_by_id uuid,
  changes jsonb NOT NULL
);

CREATE TABLE orders (
  id uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE orders ADD UNIQUE (id);
ALTER TABLE unprotected_revisions ADD CONSTRAINT unprotected_revisions_order_id_fkey FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE;
ALTER TABLE unprotected_revisions ADD CONSTRAINT unprotected_revisions_revised_by_id_fkey FOREIGN KEY (revised_by_id) REFERENCES users (id) ON DELETE SET NULL;
```

`comment_votes.user_id` is `ON DELETE SET NULL`.

```sql
CREATE TABLE comment_votes (
  user_id uuid NOT NULL,
  score smallint NOT NULL
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE comment_votes ADD CONSTRAINT comment_votes_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE SET NULL;
```

`content_votes` has `target_table`.

```sql
CREATE TABLE content_votes (
  user_id uuid NOT NULL,
  score smallint NOT NULL,
  target_table text NOT NULL
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE content_votes ADD CONSTRAINT content_votes_user_id_fkey FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;
```

`sync_cursors` is keyed by `cursor_name text` instead of a UUID.

```sql
CREATE TABLE sync_cursors (
  cursor_name text,
  PRIMARY KEY (cursor_name)
);
```

`order_history` matches the banned history pattern.

```sql
CREATE TABLE order_history ();
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-table-shape.md).
