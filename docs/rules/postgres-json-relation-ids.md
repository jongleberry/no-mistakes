<!-- cspell:ignore bytea -->

# `postgres-json-relation-ids`

Embedded SQL is supported in JavaScript and TypeScript, and in Rust
with the configured SQLx driver at maximum effort.

## Why and when

Use this rule when row references can be hidden in JSON or folded into a hash.
PostgreSQL cannot enforce those relationships or apply foreign-key delete
behavior, and queries must extract the identifiers from documents. A normal
foreign key gives the database and cleanup queries an explicit relationship.

## What it catches

For `INSERT` and `UPDATE` statements in selected migration SQL and statically
recovered executed embedded SQL, the rule examines top-level keys written by
`jsonb_build_object('key', value, ...)` or a literal object cast to `jsonb`. A
key matching `idKeyPattern` is advisory unless the same statement also writes
its mapped foreign-key column for the same table, or an `allow` entry covers
the table or JSON column. Duplicating an ID in JSON and in its mapped foreign
key column is allowed.

A positional insert into a declared runtime table can still identify the
JSON column. If the second template column is `details`, the second value in
`INSERT INTO public.mix_01 VALUES (1, '{"pigmentId":1}'::jsonb)` targets
`public.mix_01.details`. Only a matching exception on the generated table
or its column covers that write. A foreign key on the template alone cannot
prove that the generated table enforces it. Without a known column position,
a column exception cannot cover the write. A positional runtime advisory
keeps its table target and position so a previously reviewed baseline still matches.

A column list is checked in each form PostgreSQL accepts, in `UPDATE` and in
`ON CONFLICT … DO UPDATE`: `SET (kind, payload) = ($1, …)`, `= ROW($1, …)` and
`= (SELECT $1, …)`. After a `t.*` element the target column is unknown, so the
finding names the table. `MERGE` and a sub-`SELECT` used as one value, such as
`SET payload = (SELECT …)`, are skipped.

With `idKeyPattern` set, an executed query that cannot be read is an advisory, so
that a clean run does not hide a query that was never checked. Each statement of
it is judged by its own start, and each branch of a `? :`, `??`, `||` or `&&` is
a start of its own. In an item after the first of an array join, a `&&` left
side is a guard, so only its right side is query text. A `;` that only ends a
fully read statement starts no unread one when no more text can follow. It is
one only when a start is unknown or the unread part can put JSON into a column.
A `SELECT`, a `DELETE` or a `TRUNCATE` cannot. A `{ text, values }` query is
checked like the same text passed plainly, also when
a forwarding helper takes it in an argument that is not the first.

An unread `INSERT`, `UPDATE` or `MERGE` stays quiet when the unread part cannot
put JSON into a column. Every column that is written out has to be in the schema
catalog and not JSON, and a column that is not read matters only when the table
has a JSON column. Otherwise ordinary writes with one unread condition would hide
the queries that matter.

A loop can build a list of identical bind tuples for an `INSERT`. The number of
rows is unknown, but repeating `($1::jsonb)` cannot add a literal key to the SQL.
The rule can prove that for a direct `VALUES` list or a projection from
`(VALUES …)` when every push has the same shape. The query template can appear
directly or in a local `const` string, including as the `text` of an inline
query object. Parentheses around a `CASE` preserve the check on each result.
An escaped list, a projection that builds a JSON object, or an
`ON CONFLICT DO UPDATE` assignment still needs a separate proof.

A loop can build a list of bind tuples for a `VALUES` CTE. The number of
tuples does not change which columns the statement writes. When a local
constant holds that CTE and supplies the first interpolation of a plain
template, the rule checks the statement that follows it. For example, an
insert into an integer column can be clear while an update to a JSON column
using the same CTE still needs review.

Nested keys and non-literal dynamic keys are out of scope and skipped. This rule
does not infer a JSON document format. Only `jsonb_build_object` and literal objects
cast to `jsonb` are collected. Keys introduced by `json_build_object`,
`jsonb_set`, `jsonb_build_array`, `to_jsonb(row)`, or non-literal operands of
`||` are skipped. Literal operands of a `||` merge are still checked.

Separately, a `bytea` or `text` column whose name matches
`fingerprintNamePattern` is reported for each unique constraint or unique index
that includes it, including expression unique indexes on ordinary inheritance
parents (`INHERITS`). A matching column outside a unique key is clean. A composite
key containing both a real foreign-key column and a fingerprint is still
reported; confirm the relational key and use `allow` with a reason when that
content-deduplication key is intentional.

## Valid example

The examples use this excerpt from the configured catalog:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "accounts": {"columns": {"id": {"dataType": "uuid"}}},
    "orders": {
      "columns": {"id": {"dataType": "uuid"}, "account_id": {"dataType": "uuid"}, "details": {"dataType": "jsonb"}},
      "foreignKeys": {"orders_account_fkey": {"columns": ["account_id"], "referencedTable": "accounts", "referencedColumns": ["id"]}}
    },
    "invoices": {
      "columns": {"id": {"dataType": "uuid"}, "account_id": {"dataType": "uuid"}, "number": {"dataType": "text"}, "fingerprint_sha256": {"dataType": "bytea"}}
    }
  }
}
```

The JSON value duplicates an actual foreign key in the same `INSERT`:

```sql
-- db/orders.sql
CREATE TABLE orders (
  id uuid PRIMARY KEY,
  account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
  details jsonb NOT NULL
);

INSERT INTO orders (id, account_id, details)
VALUES ($1, $2, jsonb_build_object('accountId', $2::text, 'total', 10));
```

Here `keyColumnMap.accountId` is `account_id`, and the catalog confirms that
`orders.account_id` references another table. The same-statement write proves
the JSON identifier has a relational counterpart. For writes directly to a
partition leaf, migration replay also recognizes foreign keys inherited from
its parent. For positional `INSERT`s, the
catalog must supply column ordinals to prove that write. Use an explicit column
list when ordinals are unavailable.

```sql
-- db/invoices.sql
CREATE TABLE invoices (
  id uuid PRIMARY KEY,
  account_id uuid NOT NULL REFERENCES accounts (id),
  number text NOT NULL,
  fingerprint_sha256 bytea NOT NULL,
  CONSTRAINT invoices_account_number_key UNIQUE (account_id, number)
);
```

The fingerprint column is not part of a unique key, so check 2 is clean.

```sql
-- db/history.sql
-- This table's history document is explicitly excepted by configuration.
INSERT INTO invoice_revisions (id, invoice_id, changes)
VALUES ($1, $2, '{"accountId": "a1"}'::jsonb);
```

## Counterexample

Here the catalog also contains the fingerprint unique key:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "accounts": {"columns": {"id": {"dataType": "uuid"}}},
    "orders": {
      "columns": {"id": {"dataType": "uuid"}, "account_id": {"dataType": "uuid"}, "details": {"dataType": "jsonb"}},
      "foreignKeys": {"orders_account_fkey": {"columns": ["account_id"], "referencedTable": "accounts", "referencedColumns": ["id"]}}
    },
    "invoices": {
      "columns": {"id": {"dataType": "uuid"}, "account_id": {"dataType": "uuid"}, "number": {"dataType": "text"}, "fingerprint_sha256": {"dataType": "bytea"}},
      "uniqueConstraints": {"invoices_fingerprint_key": {"columns": ["fingerprint_sha256"]}}
    }
  }
}
```

`accountId` matches the configured pattern, but there is no same-row mapped
foreign key write:

```sql
-- db/orders.sql
INSERT INTO orders (id, details)
VALUES ($1, jsonb_build_object('accountId', $2::text, 'total', 10));
```

The advisory identifies `orders.details` and recommends writing the mapped
foreign-key column or adding a reasoned exception.

```sql
-- db/invoices.sql
CREATE TABLE invoices (
  id uuid PRIMARY KEY,
  account_id uuid NOT NULL REFERENCES accounts (id),
  fingerprint_sha256 bytea NOT NULL,
  CONSTRAINT invoices_fingerprint_key UNIQUE (fingerprint_sha256)
);
```

With `fingerprintNamePattern: '_sha256$'`, the fingerprint participates in a
unique key and is reported. Confirm that row references also have relational
keys; use a reasoned `allow` entry for an intentional content-deduplication key.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-json-relation-ids.md).

A schema-qualified write matches a bare catalog table only when the catalog
declares that schema. Unresolved qualified targets retain their
schema-qualified identity and cannot inherit foreign keys, column ordinals, or
allowances from another relation with the same bare name. For configured
max-effort Rust SQLx calls, the rule shares the prepared statement facts and
reports unparseable selected Rust files as incomplete.
