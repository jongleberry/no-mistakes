# `postgres-array-columns`

## Why and when

Use this rule when migrations should avoid `text[]` tag lists or `uuid[]`
reference lists. A child table or an enum keeps the values queryable. OAuth
scopes and similar protocol fields stay, with a reason on the allow entry.

A conditional table or column comment cannot change a column type. Strict replay
can still check arrays when only comment text is uncertain.

**Breaking change for strict checks.** An unconditional comment on a table
or column can establish that a table outside the selected migrations exists.
If a later cascade could remove dependent types, replay can no longer prove
the column inventory. With `unanalyzable: error`, a check that used to exit 0
can now exit 1 with an `unanalyzable` finding at the drop.

```sql
CREATE TABLE public.stocks (payload public.items);
COMMENT ON TABLE public.items IS 'inventory';
DROP TABLE IF EXISTS public.items CASCADE;
```

The same uncertainty applies to `COMMENT ON COLUMN public.items.id IS NULL`.
A drop in an unrelated schema or a drop without `CASCADE` does not create
this gap.

## What it catches/requires

The rule reads schema facts replayed from configured migration SQL; when migration evidence is absent or incomplete, a saved catalog or live connection can supply the missing facts.

A column is an array when `data_type` ends with `[]`. The element type is that
string with every trailing `[]` removed, so `integer[][]` has element type
`integer` and `character varying[]` keeps the space. Migration replay
normalizes confirmed built-in array aliases such as `pg_catalog._uuid` to
bracket spellings such as `uuid[]`. An unqualified alias requires enough
search-path evidence to establish the built-in binding. Comparison with the
configured lists is case-insensitive. Catalog enum matching is case-insensitive
for bare, unquoted element types. Qualified or quoted element types use
PostgreSQL identifier matching, including case-sensitive quoted names and the
enum's schema.

The column is skipped when the element type is in `allowElementTypes`, or when
`allowEnumElements` is set and the element type names a catalog enum.
An explicit array can still be checked when migration replay cannot resolve
its element type. If an enum exemption could apply, the rule warns and defers
that decision until the element type is resolved. A column bound to a domain
uses that binding for the enum exemption.
A confirmed catalog array alias keeps its built-in binding for this exemption,
even when an application schema contains a same-named enum.
When the migration inventory is complete, the shared exception audit reports
unused allowances it can prove. The rule warns when an unresolved column type
defers an allowance audit.
An unqualified element type matches a schema-qualified enum. A qualified
element type matches only that full name, so `audit.report_types` is not the
enum `public.report_types`.
Otherwise it is reported. An element type in `neverAllowElementTypes` uses the
never-allowed text. An `allow` entry cannot suppress that finding. The entry
is reported as `allow entry <object> cannot excuse a <type>[] column` and is
not also reported as unused.

## Valid example

```sql
CREATE TABLE oauth_clients (
  redirect_uris text[]
);
```

With a reviewed allow entry, `redirect_uris` is not a finding.
`weekday[]` is not a finding when `allowEnumElements` is true and `weekday` is
a catalog enum. `smallint[]` is not a finding when `allowElementTypes`
includes `smallint`.

## Counterexample

```sql
CREATE TABLE orders (
  tag_names text[],
  coupon_ids uuid[]
);
```

`tag_names` reports:

`column is an array (text[]); store the values as child rows or an enum, or add an allow entry with a reason`

`coupon_ids` reports:

`column is a uuid[] array; model each reference as a child row with a foreign key (uuid arrays cannot be allowlisted)`

An allow entry for `column:orders.coupon_ids` does not remove that finding. It
adds `allow entry column:orders.coupon_ids cannot excuse a uuid[] column`.

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-array-columns.md).

## Rolling back a cascading drop

A cascading routine drop can remove dependent columns. Before the rollback
below, replay cannot prove that `items.tags` survives. Rolling back to the
savepoint restores the table evidence, so the rule reports the original
`text[]` column at line 2.

```sql
CREATE SCHEMA app;
CREATE TABLE app.items (tags text[]);
BEGIN;
SAVEPOINT keep_columns;
DROP ROUTINE IF EXISTS app.retired() CASCADE;
ROLLBACK TO SAVEPOINT keep_columns;
COMMIT;
```

If the transaction commits without the rollback, replay leaves the column
uncertain and the rule skips it.
