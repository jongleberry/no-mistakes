# `postgres-status-with-lifecycle-timestamps`

## Why and when

`status = 'sent'` with `sent_at IS NULL` means two writers disagreed. A
generated column, or an append-only history table when rows return to earlier
states, keeps one source of truth.

## What it catches/requires

The rule reads table columns replayed from configured migration SQL, including `generated`
and `data_type`; a saved catalog or live connection can supply facts that replay leaves unknown. A stored status column is a column named in `statusColumns`
whose `generated` is not set. An enum is reported the same way as `text`.

A lifecycle column is not generated, stores one timestamp, and has a name
that is `<verb>_at` or ends with `_<verb>_at` for a verb in `lifecycleVerbs`.
The type is `timestamp` or `timestamptz`, optionally with a precision and
`with time zone` or `without time zone`. A domain over a scalar timestamp also counts.
For example, after `CREATE DOMAIN public.event_time AS timestamptz`,
`sent_at public.event_time` counts for `sent`. A domain over `text` or
`timestamp[]` and an array of timestamp domains do not count.
A name such as `timestamp_status`
does not count. Array types such as `timestamp[]` do not count, and neither does
a generated projection of `status`. `payment_failed_at` counts for `failed`.
`resent_at` does not count for `sent`. A `date` column does not count.
`created_at` and `updated_at` count only when those verbs are configured.
The rule excludes array-valued status columns, including domains over `text[]`.

A table matches when it has a stored status column and at least
`minLifecycleColumns` lifecycle columns. The finding is `table:<name>` and
names the first stored status column in ordinal order, then the lifecycle
columns in ordinal order. A generated `status` beside a stored `state` names
`state`. A generated status alone passes.

The rule warns when an unresolved status or lifecycle type could change
whether a table matches. A catalog supplement that only confirms a domain
name leaves its underlying storage unresolved. A catalog alone can also
leave storage unknown. For example, with a threshold of two, a known
`failed_at timestamp` and a `sent_at event_time` of unknown storage warrant a
warning on the table and column. A known enum or a domain over text does not.
If known columns already meet the threshold, the
rule reports the table. If even all candidates together fall short, it stays silent.

## Valid example

`invoices.status` is `GENERATED ALWAYS AS (...) STORED` beside `sent_at` and
`paid_at`.

```sql
CREATE TABLE invoices (
  status text GENERATED ALWAYS AS (CASE WHEN paid_at IS NULL THEN 'pending' ELSE 'paid' END) STORED,
  sent_at timestamp with time zone,
  paid_at timestamp with time zone
);
```

This `invoices` row has a stored status and only one configured lifecycle
timestamp, below `minLifecycleColumns`.

```sql
CREATE TABLE invoices (
  status text,
  sent_at timestamp with time zone
);
```

`receipts` has `sent_at` and `paid_at`, but no status column.

```sql
CREATE TABLE receipts (
  sent_at timestamp with time zone,
  paid_at timestamp with time zone
);
```

`orders.created_at` and `orders.updated_at` are not configured lifecycle
verbs, so they do not match this rule.

```sql
CREATE TABLE orders (
  status text,
  created_at timestamp with time zone,
  updated_at timestamp with time zone
);
```

## Counterexample

`deliveries` stores `state text` next to `sent_at` and `failed_at`.

```sql
CREATE TABLE deliveries (
  state text,
  sent_at timestamp with time zone,
  failed_at timestamp with time zone
);
```

`payments` stores `status payment_statuses` next to `paid_at` and
`payment_failed_at`.

```sql
CREATE TYPE payment_statuses AS ENUM ('pending', 'paid', 'failed');

CREATE TABLE payments (
  status payment_statuses,
  paid_at timestamp with time zone,
  payment_failed_at timestamp with time zone
);
```

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-status-with-lifecycle-timestamps.md).
