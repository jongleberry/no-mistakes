# `postgres-duplicate-function-body`

<!-- cspell:ignore dbmate -->

Migration replay skips rollback SQL until the next Up marker or the end of
the file. It recognizes Goose (`-- +goose Down`), dbmate (`-- migrate:down`),
sql-migrate (`-- +migrate Down`) and node-pg-migrate (`-- down migration`).
A rollback ALTER on a missing table no longer prevents comparison. Duplicate
functions defined in Up can now be reported even if Down drops one.

## Why and when

Schemas grow near-identical functions that differ only by a table name, a
column name, or the error text. Each copy has to be fixed separately, and the
copies drift. One function that uses `TG_TABLE_NAME` or `TG_ARGV` replaces
them.

## What it catches/requires

The rule compares live function definitions after migration replay. A function with no
body, or a body that fails to tokenize, is skipped. `AS '...'` is a body, and
a doubled quote inside it is one quote. Whitespace and comments are dropped,
and a trailing `;` is dropped so `END;` and `END` match. A default or comment
that contains `returns event_trigger` does not make the function an event
trigger.

Migration-only checks report routine-inventory gaps for unsupported
`DROP ROUTINE` statements with default, `RESTRICT`, or `CASCADE` behavior
and for `DROP OWNED`. A non-cascading drop with fully qualified targets limits
the gap to their schemas. With a configured schema, replay can rule out an older
gap when a later unconditional `CREATE SCHEMA` with an explicit name proves
the schema started with an empty routine inventory. An unobserved schema or a
`CREATE SCHEMA IF NOT EXISTS` can still contain routines from before the drop.
A routine move can carry a gap from a possible source schema into the
destination. The destination's original schema-creation evidence still applies.

For `DROP ROUTINE IF EXISTS warehouse.archive.legacy() RESTRICT`, a catalog
that identifies the connected database as `warehouse` limits the gap to
`archive`. A check of `app` can proceed. A missing or different database
name leaves the routine inventory uncertain even for an existing `app`.
An unconditional `CREATE SCHEMA app` after the drop still rules it out unless
a later move could bring in a routine from an older schema.

When `normalizeRaise` is true, each `RAISE` statement becomes
`RAISE <level> ? ;`. The level is `EXCEPTION`, `WARNING`, `NOTICE`, `INFO`,
`LOG`, or `DEBUG`, and defaults to `EXCEPTION`. The message, format arguments,
and `USING` options are dropped. A `;` inside a string does not end the
statement.

String literals, including dollar quotes, become `'?'`. Numbers become `0`.
When `normalizeIdentifiers` is true, non-keyword words and quoted identifiers
become `ID`, except a word immediately followed by `(` which is kept. SQL
keywords, `NEW`, `OLD`, words starting with `TG_`, `keepIdentifiers`, and
operators stay in uppercase where they are words.
The table of `INSERT INTO t (cols)` is a name, not a called one, so copies that
differ only by table still match. A keyword after `.`, and common column words
such as `name`, `key` or `status`, are names too. Other keywords used as bare
column names are still compared as keywords, so such copies are not grouped.

The group key is the language, that token sequence, the search path, security,
parallel mode, null-input behavior, volatility, leakproof, `COST`, `ROWS`,
`SUPPORT`, the return contract,
whether the body is a string or a parsed `BEGIN ATOMIC` / `RETURN` expression,
and whether the routine is a trigger, an event trigger, or an ordinary
function. Every member of a
group of size at least `minClusterSize`, with at least `minTokens` tokens, is
reported as `function:<snapshot key>`. The text lists the other keys in
snapshot-key order, at most five, then `and <m> more`, and says the copies
drift so a fix has to be repeated in each copy.

## Valid example

These two functions have otherwise-matching bodies, but their calls to
`fn_touch_orders()` and `fn_touch_invoices()` stay distinct because the called
name is kept.

```sql
-- migrations/01_schema.sql
CREATE FUNCTION fn_guard_orders() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM fn_touch_orders(TG_TABLE_NAME); PERFORM set_config('app.order', TG_TABLE_NAME, true); RAISE EXCEPTION '% is immutable', TG_TABLE_NAME; RETURN NEW; END $$;

CREATE FUNCTION fn_guard_invoices() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM fn_touch_invoices(TG_TABLE_NAME); PERFORM set_config('app.order', TG_TABLE_NAME, true); RAISE EXCEPTION '% is immutable', TG_TABLE_NAME; RETURN NEW; END $$;
```

## Counterexample

`fn_reject_orders_update`, `fn_reject_invoices_update`, and
`fn_reject_refunds_update` have enough tokens to pass `minTokens` and normalize
to the same body, including a copy that uses `USING ERRCODE` or a format
argument. `NEW.title IS DISTINCT FROM OLD.title` matches `NEW.body IS DISTINCT
FROM OLD.body` while `normalizeIdentifiers` is true.

```sql
-- migrations/01_schema.sql
CREATE FUNCTION fn_reject_orders_update() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM fn_verify_record(TG_TABLE_NAME); IF NEW.id IS NULL THEN RAISE EXCEPTION 'orders rows are immutable'; END IF; RETURN NEW; END $$;

CREATE FUNCTION fn_reject_invoices_update() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM fn_verify_record(TG_TABLE_NAME); IF NEW.id IS NULL THEN RAISE EXCEPTION 'invoices rows are immutable'; END IF; RETURN NEW; END $$;

CREATE FUNCTION fn_reject_refunds_update() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM fn_verify_record(TG_TABLE_NAME); IF NEW.id IS NULL THEN RAISE EXCEPTION 'refunds rows are immutable' USING ERRCODE = '23514'; END IF; RETURN NEW; END $$;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-duplicate-function-body.md).
