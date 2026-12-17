<!-- cspell:ignore citext -->

# `postgres-relational-storage`

## Why and when

Flag columns that store relationships outside a foreign key. A complete schema
catalog reports an unknown column type, a `uuid[]` column, a UUID or encoded-id
column with no foreign key, a `json` or `jsonb` column that has not been
reviewed, and an exception that no longer names a column the rule would report.

This rule reads schema facts prepared from configured migration SQL and an
optional saved catalog or live database supplement. Product-specific types and
reviewed exceptions are parameters. The rule is off until configured. See the
[schema supplement guide](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for input selection and skip behavior. When a migration column's type cannot be
resolved, the rule warns and defers that column's storage and alias checks. A proven primary key
cannot use an `aliases` or `opaqueIds` exception, so those entries can still be
stale. An `opaqueJson` exception waits for the column type.

## Valid example

A primary key, a foreign key (including one that is not validated, or a
composite key), and an identity column (`a`, `d`, `always`, or `by default`)
are exempt from identifier findings and need no exception. A `uuid[]` column
that is a primary key still reports the array finding. A generated or default
copy of a primary or foreign key, and a `CHECK` with a direct `=` to the
primary key, are quiet only when an `aliases` entry names that column.
Reviewed tokens and JSON columns are quiet when `opaqueIds` or `opaqueJson`
names them.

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
3. The column is scalar `uuid` or a scalar encoded-id type, and it is not the
   table's primary key, not part of any foreign key, and not an identity column:
   `column is a <type> identifier with no foreign key; add a foreign key, or list it under opaqueIds or aliases with a reason`.
4. The column is scalar `json` or `jsonb`:
   `column is <json|jsonb> and is not listed in opaqueJson with a reason`.

`json[]`, `jsonb[]`, and encoded-id arrays such as `user_id[]` are known arrays.
They are not the JSON review and not identifier findings.
[`postgres-array-columns`](postgres-array-columns.md) covers other arrays.

An `aliases` entry suppresses an identifier finding only when the column is a
generated foreign-key alias or a self-root alias. A generated foreign-key alias
has a `generatedExpression` or `defaultExpression` that parses to one column,
and that column participates in a foreign key on the same table. A self-root
alias is the same kind of expression pointing at a primary-key column, or a
`CHECK` constraint (validated or not) with a direct `=` between this column and
a primary-key column, including inside `AND`. An `OR`, a cast, a function call,
or a `NOT` around the comparison does not count. An unparsed check does not
count. If the entry names an identifier the rule would still report and the
shape does not match, the rule reports the identifier and
`alias entry <object> is not a generated foreign-key or self-root alias`.

`opaqueIds` suppresses only an identifier finding. `opaqueJson` suppresses only
a JSON finding. A column that is exempt because it is a primary key, foreign
key, or identity column is not an identifier finding, so an exception on it is
unused. An exception that names a missing column, or a column that would not be
reported, is unused too.

Unused entries are `unused-allow-entry` diagnostics on their configuration
entries under the shared `reportUnusedAllowEntries` policy. A custom `message`
does not replace them. When both `opaqueIds` and a valid alias name the same
identifier, both are used and the finding is suppressed once. When `opaqueIds`
covers the column and the alias shape does not match, the identifier stays
suppressed, the mismatch is not reported, and the alias entry is unused.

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

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-relational-storage.md).
