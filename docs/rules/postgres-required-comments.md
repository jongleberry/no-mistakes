# `postgres-required-comments`

## Why and when

A schema comment is the documentation that travels with the database. It shows
up in psql, in generated types, and in AI tooling. Without a check, new tables
and views land with no `COMMENT ON`.

A conditional temporary table can shadow an unqualified comment without
changing the permanent column’s name or type. After commit, a temporary
binding declared with `ON COMMIT DROP` expires. Another possible binding
that survives commit keeps the target uncertain.

A table comment is independent of its column definitions. An unresolved
`LIKE` source can hide columns and their comments, but it cannot change a
comment on the destination table. A conditional change to that table comment
still leaves the table check uncertain.

## What it catches/requires

The rule reads comments replayed from configured migration SQL; a saved catalog or live connection can supply facts that replay leaves unknown. A comment is missing when it
is absent or when its trimmed length is below `minLength`. Whitespace alone
counts as missing. `table` includes partitioned tables, and a column comment
recorded on the partitioned parent counts.

- `table:<name>`: `table has no COMMENT ON TABLE`, or
  `table comment is shorter than <minLength> characters`. The finding also
  says to add `COMMENT ON` with at least `minLength` characters.
- `column:<table>.<column>`: `column has no COMMENT ON COLUMN`, or
  `column comment is shorter than <minLength> characters`.
- `view:<name>`: `view has no COMMENT ON VIEW`, or
  `view comment is shorter than <minLength> characters`.
- `materialized-view:<name>`: `materialized view has no COMMENT ON MATERIALIZED VIEW`,
  or `materialized view comment is shorter than <minLength> characters`.

When `column` is selected, an empty `columnNamePatterns` list checks every
column. Otherwise a column is checked only when its name matches one pattern.
`exemptColumnNamePatterns` is applied after that and skips the column even
when a pattern selected it.

Migration replay defers a selected column's missing-comment check and warns
when both the column type and comment evidence are unresolved. A recorded
comment, an explicit comment removal, or a compatible catalog observation
provides comment evidence.

A complete catalog can fill missing columns without replacing a comment
that replay proves on a known column. For example, a missing `LIKE` source
leaves the inventory incomplete, but a later `COMMENT ON COLUMN ... IS NULL`
still removes an older catalog comment. A column known only from the catalog
keeps its observed comment.
A conditional drop or rename alone preserves the comment if the column
survives. If a later operation reuses its name, the replacement takes its
observed comment until a new unconditional comment establishes the value.
Locally declared child columns survive a parent drop. A type change alone
preserves the comment.

A conditional `COMMENT ON COLUMN` makes the targeted comment uncertain
only when it could change the recorded value.
For example, if a branch could remove a short comment, the rule skips the
length check for that column and still checks its siblings. An ordering
catalog supplies names and types only. A later unconditional comment,
including `IS NULL`, or a complete catalog can settle the comment again.

## Valid example

`COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment'`.
The same migration also documents `orders.display_name`, a regular view, and a
materialized view.

```sql
CREATE TABLE orders (
  display_name text
);

CREATE VIEW active_orders AS
  SELECT display_name FROM orders WHERE display_name IS NOT NULL;
CREATE MATERIALIZED VIEW daily_order_totals AS SELECT count(*) FROM orders;

COMMENT ON COLUMN orders.display_name IS 'Customer visible display name';
COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment';
COMMENT ON VIEW active_orders IS 'Orders that can still be changed';
COMMENT ON MATERIALIZED VIEW daily_order_totals IS 'Daily count of all orders';
```

## Counterexample

`orders` has no comment. The other three independent examples omit a selected
column, view, or materialized-view comment while keeping unrelated objects
commented.

```sql
CREATE TABLE orders (
  id uuid
);
```

`orders.display_name` has no column comment.

```sql
CREATE TABLE orders (
  id uuid,
  display_name text
);

COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment';
```

`active_orders` has no view comment.

```sql
CREATE TABLE orders (
  id uuid
);

CREATE VIEW active_orders AS SELECT id FROM orders;

COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment';
```

`daily_order_totals` has no materialized-view comment.

```sql
CREATE TABLE orders (
  id uuid
);

CREATE MATERIALIZED VIEW daily_order_totals AS SELECT count(*) FROM orders;

COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment';
```

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-required-comments.md).
