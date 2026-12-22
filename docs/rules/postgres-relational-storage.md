<!-- cspell:ignore citext bpchar uuidv nonnulls -->

# `postgres-relational-storage`

## Why and when

Flag columns that store relationships outside a foreign key. A complete schema
catalog reports an unknown column type, a `uuid[]` column, a UUID or encoded-id
column with no foreign key, an optional unbacked sole UUID primary key, a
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
type, and a `sharedPrimaryKeys` exception waits for unresolved sole primary
keys.

## Valid example

A primary key (unless `checkSharedPrimaryKeys` is enabled), a foreign key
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
a JSON finding, and `sharedPrimaryKeys` suppresses only a shared primary-key
finding. Each exception list accepts exact `column:<table>.<column>` entries or
regular expression `pattern` entries matched against `<table>.<column>`. An
exception or `encodedIdNamePatterns` entry that matches nothing is reported as
stale:

`{catalog}: stale postgres-relational-storage <list> entry: <object-or-pattern>`

The stale finding is on line 1 and its `target` is the object or pattern. A
custom `message` does not replace it.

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
