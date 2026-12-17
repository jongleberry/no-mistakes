<!-- cspell:ignore itms ordr xamazon -->

# `postgres-object-naming`

## Why and when

Use this rule when migration replay is the source of truth for table, column,
index, trigger, function, view, and enum names. It keeps abbreviations from
collapsing into initialisms and keeps plural, spelling, and `__` conventions
in one place.

Replay also checks routines recovered from unconditional `DO` blocks. A
function pattern of `^fn_` flags the recovered trigger function
`audit_account()` at its declaration, while `fn_audit_account()` passes.

## What it catches/requires

Each configured `patterns` kind is applied with `Regex::is_match`. Unset kinds
are not checked. Tables and partitioned tables use `table`. Columns use
`column`. A unique index uses `uniqueIndex` when that pattern is set, and
`index` otherwise. Trigger functions must match `function` and, when set,
`triggerFunction`. Functions that return `event_trigger` use
`triggerFunction` as well. Materialized views use `materializedView` and do not fall
back to `view`. Schema-qualified snapshot keys are checked by their last
identifier. Quoted function names keep parentheses that sit inside the quotes.
A spelling value must not be empty. Finding targets and `allow` entries keep the full snapshot key.
An inline flag such as `(?i)` that is still active at `{table}` applies to
both sides. That includes a flag in the middle of the prefix, such as
`^idx_(?i){table}__[a-z]+$`. `{table}` inside a verbose-mode `#` comment is
not a placeholder, including inside a scoped group such as `(?x:...)`, and
neither is a flag written inside that comment. A verbose flag turned on
inside a group ends when that group ends, so a later `#` stays literal.
`{table}` cannot sit next to a boundary wrapped in a group such as `(?:\b)`.
`{table}` cannot sit next to a zero-width assertion such as `\b` or `\z`,
including when verbose mode ignores the space between them. A `{table}`
match has to cover its
whole prefix and suffix, so a multiline `$` cannot stop at an earlier line.

`{table}` stands for the unqualified owning table. A matching abbreviation
keeps every word, in order, with the first letter and at least `minLetters`
characters taken from the word. The mismatch text suggests one abbreviation
per word: keep the first character and the later consonants, then use a prefix
of the original word when that skeleton is shorter than `minLetters`. At
`minLetters: 3`, `order_line_items` is suggested as `ordr_lin_itms`. Tokens inside a matched `{table}` middle are
skipped only when that token also appears in the real table name. An
abbreviation-only token, such as a denied `cfg` standing in for
`configuration`, is still reported.

A denied token already inside its configured replacement is accepted when the
whole replacement aligns on `_` boundaries at that occurrence. With
`deniedTokens: [{token: ses, replacement: amazon_ses}]`,
`amazon_ses_bounce_events`, `prefix_amazon_ses`, and columns, indexes, or enums
using `amazon_ses` pass. `ses_bounce_events`, `bounce_ses_events`,
`amazon_x_ses_events`, and `xamazon_ses_events` fail. Each occurrence is checked:
`amazon_ses_ses_events` still reports its second `ses`. Matching ignores ASCII
case, as token denial does. Single-word replacements retain the same behavior:
`{token: cfg, replacement: configuration}` reports `app_cfg_values`.

Plural checks, when enabled, require the last word to be plural and reject
other plural words unless they are uncountable. `tableMinWords` counts `_`
words on tables only. The suggestion adds enough `owner` and `part` prefixes
to reach that minimum. When `doubleUnderscore` is present, `__` in a table,
view, or enum must match `allowPattern`, or every `__` is reported if the
pattern is omitted.

When plural checks cover only tables, a conditional `CREATE TYPE ... AS ENUM`
leaves the table inventory unchanged. For example, if the only table is
`jobs`, the audit reports `^retired_jobs$` in `plural.ignorePatterns` as
unused. Key and storage checks still need evidence of which type a column
uses on the active `search_path`.

## Valid example

`idx_ord_line_itms__order_id` on `order_line_items` matches
`^idx_{table}__[a-z0-9_]+$` when abbreviations are enabled.
`account_people` ends in the irregular plural `people`. The primary index
`orders_pkey` on `user_orders` is treated as constraint-backed even though the
snapshot omits `constraintBacked`. It is skipped while
`checkConstraintBackedIndexes` stays at its default `false`.

```sql
CREATE TABLE order_line_items (
  order_id bigint
);

CREATE TABLE account_people ();

CREATE TABLE user_orders ();

CREATE INDEX idx_ord_line_itms__order_id ON order_line_items (order_id);
```

## Counterexample

The first case has an index name that does not match the configured pattern.

```sql
CREATE TABLE order_line_items (
  order_id bigint
);

CREATE INDEX idx_oli__order_id ON order_line_items (order_id);
```

`invoice_line` ends in the singular `line`.

```sql
CREATE TABLE invoice_line ();
```

`app_cfg_values` contains the denied token `cfg`.

```sql
CREATE TABLE app_cfg_values ();
```

The findings include:

- `index name does not match pattern ^idx_{table}__[a-z0-9_]+$`
- `table name must end in a plural word; "line" is singular`
- `name uses denied token "cfg"; use "configuration"`

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-object-naming.md).
