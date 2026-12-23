# `postgres-idempotent-insert`

## Why and when

Use this rule for SQL that workers, retries, or notification replay may run
more than once. Identity-preserving `INSERT` prevents duplicate rows and
non-convergent `now()` / `gen_random_uuid()` rewrites.

## What it catches/requires

Executed inserts must include `ON CONFLICT` or a top-level conjunctive
`WHERE NOT EXISTS`. Whether `NOT EXISTS` is conjunctive follows its effective
polarity through `NOT`, parentheses, `AND`, and `OR`, so `NOT (true OR EXISTS
(...))` is a guard and `NOT (false AND EXISTS (...))` is not. `NOT EXISTS` is a sequential-replay heuristic: under
`READ COMMITTED`, concurrent statements can both pass the guard, so prefer
`ON CONFLICT` with a unique arbiter when writers can overlap. `DO UPDATE` SET
lists must be convergent; volatile functions may only follow a self-reference
in `COALESCE`; arbiter columns must stay `EXCLUDED` or unchanged; triggers that
re-fire on replay are findings unless allowlisted; allowlisted triggers that
write generated-arbiter source columns still fail. A conjunctive `DO UPDATE`
`WHERE` that proves any one assigned `EXCLUDED` column (`IS DISTINCT FROM
EXCLUDED` or `IS NULL AND EXCLUDED IS NOT NULL`) is a no-op for `AFTER UPDATE`
row triggers, because Postgres skips the whole update when `WHERE` is false.
A proof column listed in `triggerWrittenColumns` for any applicable trigger
still fails: another function on the same update, a `BEFORE` / `INSTEAD OF` /
`AFTER INSERT` function, or a statement-level UPDATE function can rewrite the
column so the next replay sees a true `WHERE`. The proven INSERT value must
also be stable (literal, null, placeholder, or a `COALESCE`/`GREATEST`/`LEAST`
of those). Volatile INSERT values (`now()`, `CURRENT_TIMESTAMP`), relative
datetime literals (`'now'`, `N'now'`, `U&'now'`), `DEFAULT`, `OVERRIDING USER VALUE`,
omitted columns, `SELECT *`, SELECT column references, and sources without a
column list still fail. Disjunctive `WHERE` and constant `SET` plus a matching
`WHERE` still fail.

A `SET` target that writes part of a column (a subscript, a slice, or a field of
a composite) must also choose the same part on every replay. A subscript or
slice bound is stable when everything in it is a constant, an `EXCLUDED` value
(including an element of an `EXCLUDED` array), or a conflict column of the
target row that the same `DO UPDATE` does not assign: the conflicting row holds
the proposed value there. Any other column of the target row is not stable:
`values[foo.values[1]] = 2` changes another element each time, while
`values[1] = 2`, `values[EXCLUDED.position] = 2` and, under
`ON CONFLICT (id)`, `values[foo.id] = 2` do not. Assigning part of a column from
the column itself is not a self-assignment.

Declaring a function or procedure with a `BEGIN ATOMIC` body runs nothing, so
its `INSERT`s are not replayed inserts, just as with a quoted body. A `LOCK
TABLE` statement inside a `DO` block inserts nothing.

Expression conflict targets also protect every column that the expression
references. For example, `ON CONFLICT (lower(email)) DO UPDATE SET email = 'b'`
is a finding; `email = email` and `email = EXCLUDED.email` are accepted. Mixed
targets such as `(email, lower(name))` check both dependencies. The rule proves
dependencies for identifiers (including qualified and quoted names), nested
expressions, casts, unary and binary operations, and ordinary positional
function arguments. Operator classes and other expression forms, including
`CASE` and subqueries, cannot be proven complete. A dependency of a single-column
expression still passes when assigned its matching `EXCLUDED` value or itself.
For an expression combining columns, such as `(a + b)`, every dependency must
be assigned its matching `EXCLUDED` value, or the expression must remain
unchanged. Assigning only `a = EXCLUDED.a` could move the conflict key and make
the next replay insert a second row. Separate target expressions such as
`(a, lower(b))` remain independent. Other non-self assignments report an
explicit proof failure. This conservative result may include an unrelated assignment;
simplify the expression or use a rule suppression when you have verified its
safety.

When `schemaCatalogPath` points to a complete `no-mistakes postgres catalog`
snapshot, generated-column and baseline active-trigger facts come from that
catalog without needing `CREATE TABLE` or `CREATE TRIGGER` statements in
`sqlInclude`. If both the complete catalog and selected SQL describe a table,
the complete catalog wins for that table's columns and generated expressions:
`sqlInclude` defaults to `**/*.sql`, so repositories with historical migrations
often retain early `CREATE TABLE` statements that do not reflect later `ALTER
TABLE` column additions, drops, or generated-expression changes captured in the
authoritative post-migration catalog. Inline `CREATE TABLE`, `ALTER TABLE`, and
`DROP TABLE` events in selected SQL remain a position-ordered fallback only for
tables absent from the catalog (such as a new table created and seeded in the
same unapplied migration), and tables declared with `AS SELECT`, `LIKE`,
`INHERITS`, or `PARTITION OF` are recognized as known tables (reporting an
unproven generated arbiter rather than a missing table when a `DO UPDATE`
arbiter cannot be proven from local column definitions). Active
triggers in the catalog form the baseline installed state, and positioned
`CREATE TRIGGER` / `DROP TRIGGER` statements in selected SQL advance that
timeline in file and statement order. Setting `schemaCatalogPath` on the rule
itself fails the check when the catalog is missing, invalid, or ordering-only;
when `schemaCatalogPath` is inherited from `projects.<name>.postgres` and is
not a valid complete catalog (for example an ordering-only project catalog), the
rule behaves as it does with no catalog.

## Valid example

```sql
INSERT INTO items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
```

A conjunctive `WHERE` on any one assigned `EXCLUDED` column is also enough
for `AFTER UPDATE` row triggers, even when the trigger watches a different
assigned column:

```sql
INSERT INTO items (id, a, b) VALUES (1, 'x', 'y')
ON CONFLICT (id) DO UPDATE SET a = EXCLUDED.a, b = EXCLUDED.b
WHERE items.b IS DISTINCT FROM EXCLUDED.b;
```

## Counterexample

```sql
INSERT INTO items (id, seen) VALUES (1, now())
ON CONFLICT (id) DO UPDATE SET seen = now();
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-idempotent-insert.md).

For configured Rust SQLx calls, a recovered trigger definition can affect a
later insert in the same file. A similarly named function from another
library supplies no trigger evidence.
