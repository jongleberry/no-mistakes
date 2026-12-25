<!-- cspell:ignore citext bpchar uuidv nonnulls -->

# `postgres-relational-storage`

## Why and when

Flag columns that store relationships outside a foreign key. A complete schema
catalog reports an unknown column type, a `uuid[]` column, a UUID or encoded-id
column with no foreign key, an optional unbacked sole UUID primary key or
composite primary key member, a
`json` or `jsonb` column that has not been reviewed, and an exception or name
pattern that no longer matches a column the rule would cover.

This rule reads schema facts prepared from configured migration SQL and an
optional saved catalog or live database supplement. Product-specific types,
name patterns, and reviewed exceptions are parameters. The rule is off until
configured. See the
[schema supplement guide](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for input selection and skip behavior. When a migration column's type cannot be
resolved, the rule warns and defers that column's storage and alias checks. A
proven primary key cannot use an `aliases` or `opaqueIds` exception, so those
entries can still be stale. An `opaqueJson` exception waits for the column
type, and a `sharedPrimaryKeys` or `compositePrimaryKeys` exception waits for
unresolved primary keys.

## Composite primary keys

By default every member of a composite primary key is exempt, like any primary
key. A child or link table usually holds its references there, so the exemption
can hide a column that nothing backs. `checkCompositePrimaryKeys` reports a
`uuid` or encoded-id member that is in no foreign key and has no generator.

A member in any foreign key stays quiet, including a multi-column or not
validated one. Without a further option, a member that is an identity, or has a
`uuidv7()` or `gen_random_uuid()` default, is taken as the row's own id, such as
`id` in the `(id, created_at)` key of a partitioned table. A unique constraint
does not say what a member refers to, so it changes nothing. A table whose
constraints are unknown, for example because of an exclusion constraint in
migration SQL, stays unresolved.

```sql
CREATE TABLE posts (id uuid PRIMARY KEY DEFAULT uuidv7());

-- Reported: actor_id refers to a row that nothing checks.
CREATE TABLE post_likes (
  post_id uuid REFERENCES posts (id),
  actor_id uuid,
  PRIMARY KEY (post_id, actor_id)
);

-- Quiet: id is this table's own generated id.
CREATE TABLE events (
  id uuid DEFAULT uuidv7(),
  created_at timestamptz,
  PRIMARY KEY (id, created_at)
) PARTITION BY RANGE (created_at);
```

### Generated members

A generator does not show that a member is the row's own id. It can also hide a
reference that lost, or never had, its foreign key:

```sql
-- parent_id refers to a row, but its generator keeps it quiet by default.
CREATE TABLE links (
  owner_id uuid NOT NULL,
  parent_id uuid NOT NULL DEFAULT uuidv7(),
  PRIMARY KEY (owner_id, parent_id)
);
```

`checkGeneratedCompositePrimaryKeys` is for a schema where every such member
must point to a row. It also reports a member with a `uuidv7()` or
`gen_random_uuid()` default that is in no foreign key. The schema cannot tell
`links.parent_id` from `events.id`, so the rule does not guess from the name: it
reports both, and a reviewed `compositePrimaryKeys` entry marks the row's own
id. An identity member stays quiet, because its number is always the row's own.
The option is off by default. The
[saved example](../../test-cases/rules/postgres-relational-storage/fixture/generated-composite-keys/schema.sql)
holds each case.

## Valid example

A primary key (unless `checkSharedPrimaryKeys` or `checkCompositePrimaryKeys`
is enabled), a foreign key
(including one that is not validated, or a composite key), and an identity
column (`a`, `d`, `always`, or `by default`) are exempt from identifier
findings and need no exception. A `uuid[]` column that is a primary key still
reports the array finding. A generated or default copy of a primary or foreign
key, a generated `COALESCE(...)` alias backed by foreign keys and a validated
exactly-one `CHECK`, a generated `CASE` self-root alias backed by a validated
self-reference foreign key and sole primary key, and a `CHECK` with a direct
`=` to the primary key are quiet only when an `aliases` entry names or matches
that column. Reviewed tokens and JSON columns are quiet when `opaqueIds` or
`opaqueJson` names or matches them.

```sql
CREATE TABLE orders (
  id uuid,
  customer_id uuid,
  parent_id uuid,
  token uuid,
  note jsonb,
  PRIMARY KEY (id)
);

CREATE TABLE customers (
  id uuid,
  PRIMARY KEY (id)
);

ALTER TABLE orders ADD CONSTRAINT orders_customer_id_fkey FOREIGN KEY (customer_id) REFERENCES customers (id);

ALTER TABLE orders ADD CONSTRAINT orders_parent_id_check CHECK ((parent_id = id));
```

## What it requires

For each logical table, the rule looks at each column and reports at most one
policy finding, in this order:

1. The element type is `uuid` and the type is an array, including `uuid[][]`:
   `column is a uuid[] array; model each reference as a child row with a foreign key`.
2. The element type is not a built-in PostgreSQL type, a catalog enum, or an
   `allowedTypes` / `encodedIdTypes` entry. The message keeps the original
   `dataType`. Enum matching uses that same spelling of the catalog key.
   The unqualified name matches only when the enum is in the catalog schema.
   A dot inside double quotes stays in that name.
   An unqualified name does not match an enum from another schema.
3. The column is scalar `uuid`, a scalar `encodedIdTypes` type, or a scalar
   text column (`text`, `varchar`, `character varying`, `char`, `character`,
   `bpchar`) whose name matches `encodedIdNamePatterns`:
   - When `checkSharedPrimaryKeys` is enabled and the column is a sole scalar
     `uuid` primary key with no foreign key and no generator (`identity`,
     `uuidv7()`, `gen_random_uuid()`):
     `column is a sole uuid primary key with no foreign key and no generator (identity, uuidv7(), gen_random_uuid()); add a foreign key, add a generator, or list it under sharedPrimaryKeys with a reason`.
   - When `checkCompositePrimaryKeys` is enabled and the column is a member of a
     composite primary key with no foreign key and no generator:
     `column is a composite primary key member with no foreign key and no generator (identity, uuidv7(), gen_random_uuid()); add a foreign key, add a generator if it is the row's own id, or list it under compositePrimaryKeys with a reason`.
     With `checkGeneratedCompositePrimaryKeys`, only an identity counts as a
     generator, and the message is
     `column is a composite primary key member with no foreign key, and checkGeneratedCompositePrimaryKeys does not accept a uuidv7() or gen_random_uuid() default in its place; add a foreign key, or list it under compositePrimaryKeys with a reason if it is the row's own id`.
   - Otherwise, when the column is not the table's primary key, not part of any
     foreign key, and not an identity column:
     `column is a <type> identifier with no foreign key; add a foreign key, or list it under opaqueIds or aliases with a reason`.
4. When `checkJson` is enabled (the default), the column is scalar `json` or
   `jsonb`:
   `column is <json|jsonb> and is not listed in opaqueJson with a reason`.

`json[]`, `jsonb[]`, and encoded-id arrays such as `user_id[]` are known arrays.
They are not the JSON review and not identifier findings.
[`postgres-array-columns`](postgres-array-columns.md) covers other arrays.

An `aliases` entry suppresses an identifier finding only when the column
matches one of these proven shapes:

- **Single-column copy**: a `generatedExpression` or `defaultExpression` that
  parses to one column participating in a primary or foreign key on the same
  table.
- **Self-root `CHECK`**: a `CHECK` constraint (validated or not) with a direct
  `=` between this column and a primary-key column, including inside `AND`. An
  `OR`, a cast, a function call, or a `NOT` around the comparison does not
  count.
- **Multi-column `COALESCE`**: a `generatedExpression` that parses to
  `COALESCE(c1, c2, ...)` over two or more distinct columns on the same table
  where every source column has a foreign key and a validated `CHECK` proves
  exactly one source is non-null (`num_nonnulls(...) = 1`,
  `num_nulls(...) = N - 1`, two-column `IS NOT NULL` / `IS NULL` `<>`, or
  disjoint `OR` branches of exact-one `AND` checks). When either proof is
  missing, the mismatch names which part is missing.
- **Generated self-root `CASE`**: a `generatedExpression` that parses to
  `CASE WHEN <parent> IS NULL THEN <pk> [ELSE NULL] END` (or the equivalent
  `IS NOT NULL` form) where `<parent>` has a validated self-reference foreign
  key to this column and `<pk>` is the table's sole primary key. When either
  proof is missing, the mismatch names which part is missing.

An unparsed or unrecognized expression falls back to:
`alias entry <object> is not a generated foreign-key or self-root alias`.

`opaqueIds` suppresses only an identifier finding, `opaqueJson` suppresses only
a JSON finding, `sharedPrimaryKeys` suppresses only a shared primary-key
finding, and `compositePrimaryKeys` suppresses only a composite primary-key
finding. Each exception list accepts exact `column:<table>.<column>` entries or
regular expression `pattern` entries matched against `<table>.<column>`. An
exception or `encodedIdNamePatterns` entry that matches nothing is reported as
stale:

`{config}: stale postgres-relational-storage <list> entry: <object-or-pattern>; nothing needs it, so remove the entry`

The stale finding is on the line of the entry in the config file, and its
`target` is the object or pattern. A custom `message` does not replace it.

## Counterexample

`coupon_ids` is `uuid[]`, `owner_id` is a UUID with no foreign key, `login` is
an encoded id with no foreign key, `payload` is `jsonb` without a review, and `kind`
is not a built-in type, a catalog enum, or an allowed type:

```sql
CREATE DOMAIN user_id AS uuid;
CREATE DOMAIN order_kind AS text;

CREATE TABLE orders (
  id uuid,
  coupon_ids uuid[],
  owner_id uuid,
  login user_id,
  payload jsonb,
  kind order_kind,
  PRIMARY KEY (id)
);
```

Findings name `column:<table>.<column>` at the column's defining migration line when replay supplies its location.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-relational-storage.md).
