# `postgres-identifier-length`

## Why and when

Use this rule on checked-in migrations. A 64-byte index or constraint name is
stored under a shorter identity, and a later migration that repeats the same
prefix can collide with it.

## What it catches/requires

Every identifier the SQL declares must be at most `maxBytes` UTF-8 bytes
after unquoting (`"Order"` is `Order`) and after dropping a schema qualifier.
Declared names are table names, column names, inline and table `CONSTRAINT`
names, index names, trigger names, function and procedure names, view and
materialized view names and explicit view column names, names declared by `CREATE TYPE` (enums, composites, ranges, and base types), and the new name in `ALTER TABLE`
`ADD CONSTRAINT`, `ADD COLUMN`, `RENAME TO`, `RENAME COLUMN … TO`,
`RENAME CONSTRAINT … TO`, and `ALTER INDEX … RENAME TO`.

A name that is only referenced is not a finding (`REFERENCES some_long_name`).
Length is measured on the unquoted identifier, including decoded PostgreSQL
Unicode identifiers (`U&"..."` with optional `UESCAPE`). Declaration modifiers,
nested comments, and recovered static `EXECUTE` statements retain their source
locations. `RECURSIVE VIEW` names and explicit columns are retained even when the SQL
parser cannot construct that view AST. Omitted-language or explicit
`plpgsql` `DO` bodies, and plpgsql function and procedure bodies, contribute
recovered PostgreSQL declarations; other languages remain opaque. `DO LANGUAGE` bodies use their original
source lines. Routine-body declarations do not consume an outer declaration's line.
At the default 63-byte limit, the finding shows PostgreSQL's truncated prefix
on a character boundary. A smaller `maxBytes` reports the configured naming
policy without claiming that PostgreSQL truncates at that smaller limit.

## Valid example

A 63-byte name is allowed. A long name that is only referenced is allowed.

```sql
-- db/migrations/001.sql
CREATE TABLE accounts (
  id uuid REFERENCES invoice_line_items_account_id_created_at_status_currency_code(id)
);
CREATE INDEX short_idx ON accounts (id);
```

## Counterexample

```sql
-- db/migrations/001.sql
CREATE INDEX idx_invoice_line_items_account_id_created_at_status_currency_code ON invoice_line_items (account_id);
```

The finding text, after the `{file}:{line}: ` prefix, is:

`identifier "idx_invoice_line_items_account_id_created_at_status_currency_code" is 65 bytes; PostgreSQL truncates identifiers longer than 63 bytes to "idx_invoice_line_items_account_id_created_at_status_currency_co"`

That identifier is 65 bytes. The 63-byte prefix is what PostgreSQL keeps.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-identifier-length.md).
