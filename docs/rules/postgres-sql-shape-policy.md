<!-- cspell:ignore uuidv -->

# `postgres-sql-shape-policy`

Embedded SQL is supported in JavaScript and TypeScript, and in Rust
with the configured SQLx driver at maximum effort.

## Why and when

Use this rule when correlated `EXISTS (… UNION …)` has caused per-outer-row
set-operation scans, and you want a fail-closed shape ban instead of a
table-specific allowlist.

## What it catches/requires

When `correlated-exists-set-operation` is banned, an `EXISTS` whose subquery
is a set operation is a finding when a qualified `table.column` in that
subquery names a relation that is not local to the subquery's FROM/WITH
(including SELECT-list and HAVING `EXISTS`). Set operations nested inside a
derived-table `FROM` of the `EXISTS` subquery are not this shape.

When `not-in-subquery` is banned, `NOT IN (SELECT …)` and
`NOT (… IN (SELECT …))` are findings. `NOT IN` of a value list and `IN (SELECT …)`
are not. When `count-for-existence` is banned, a built-in `COUNT(*)` compared
with 0 or 1 to test existence is a finding: `> 0`, `>= 1`, `<> 0`, `!= 0`,
`= 0`, `< 1`, `<= 0`, and the mirrored forms. The count may be a scalar
subquery with no `GROUP BY`, or a bare `COUNT(*)` in a SELECT list, WHERE, or
HAVING of a query with no `GROUP BY`.
Grouped `HAVING COUNT(*) > 0` and comparisons with any other number are not
findings. Lowercase quoted built-ins (`"count"` or `pg_catalog."count"`) are
recognized; quoted uppercase or custom-schema functions are excluded.

When `count-boolean-expression` is banned, `COUNT` of a boolean expression
counts false values as well as true. With migration or supplemental schema evidence, the
rule also checks bare column arguments that resolve to a boolean column in a
SELECT with one direct base table. Use `COUNT(*) FILTER (WHERE ...)` to count
true values.
When the same SQL glob selects migrations and queries, a bare column counts
as boolean only if replay established its current boolean type in an earlier
file or on an earlier line. A later type change cannot prove the earlier type.
The current table and column names must also predate the query. For an
explicit search path the first schema selects the candidate. Pending DDL can change the type visible to a query.
For example, after `ALTER COLUMN active TYPE external_flag` in a transaction,
`COUNT(active)` can include false values if replay cannot establish the custom
type. The finding asks you to verify the type before counting.

A parsed COUNT with a possible boolean argument remains a finding under
`unanalyzable: report`, `advise`, and `ignore`. The uncertainty concerns
which column the query reads or what type it has. The rule can still
identify the risky expression. This applies to pending DDL, an ambiguous
search path, and a shadow relation whose existence alone is known.

For example, after a bare `DROP TABLE IF EXISTS staging`, a qualified
`CREATE TABLE public.staging (flag boolean)` can supply the source of
`ALTER TABLE IF EXISTS staging RENAME TO items`. If the old `public.items`
was dropped, its former integer column cannot establish that the new
`COUNT(flag)` is safe. With an unresolved path the rule reports uncertainty.
A skipped rename that leaves an existing integer column intact is clean.

With `defaultSearchPath: [analyst, public]`, an inventory can establish that
`analyst.items` exists without describing its columns. In that case,
`SELECT COUNT(active) FROM items` reports an uncertain type. A later
`public.items` cannot supply that type. Qualify the intended table or provide
its column metadata. A proven integer column passes.

With the default search path, replay now reports a definite finding when
a table created or renamed before the query supplies a boolean column,
even if a later view takes the same name. For example, `COUNT(active)`
on `replaced_flags` counts both true and false values before the table is
dropped. A replacement view that exposes `1 AS active` leaves the earlier
finding intact. Counting that integer after the replacement passes.


Recursive changes use committed inheritance and partition links from the
catalog at read time. Replay captures pending links when the parent ALTER
runs. Detaching a child later does not undo a type change it already received.
A later attachment or an `ALTER TABLE ONLY` on a parent leaves an independent
child’s boolean evidence intact.
Unrelated changes in a different known schema leave the read eligible.
Rollback restores the prior evidence, including at a savepoint.
`SET search_path TO DEFAULT` restores the same lookup as `RESET search_path`.
A role schema can hide a boolean column behind a same-named integer column.
When the restored path is unknown, the finding explains this uncertainty.
Schema-qualified reads bypass that lookup.
Copied and inherited columns begin at the destination declaration.
Explicit boolean expressions work independently of replay.

Correlation is a syntax heuristic: only qualified references count, an
aliased inner relation hides its base name, `schema.table.col` uses the table
component, UNION branches share one local-name set, and nested subquery
scopes are not tracked.

A returned template whose leading text cannot start a SQL statement, such as
HTML, is not reported as unrecoverable SQL: it was never going to be a query.
When nothing readable comes before the first interpolation, the rule cannot tell
and still reports it.

When migrations are configured but prove no table, and no selected file declares
one, the rule reports once that table-dependent shapes were not checked. A wrong folder name
would otherwise give a run that looks clean and checked nothing against a table.

## Valid example

```sql
SELECT 1 WHERE EXISTS (
  SELECT 1 FROM topics WHERE id = $1
  UNION ALL
  SELECT 1 FROM topics WHERE id = $1
);
```

```sql
SELECT id FROM accounts a WHERE NOT EXISTS (SELECT 1 FROM bans b WHERE b.account_id = a.id);
```

```sql
SELECT id FROM accounts WHERE id NOT IN (1, 2, 3);
```

```sql
SELECT account_id FROM orders GROUP BY account_id HAVING COUNT(*) > 0;
```

```sql
SELECT COUNT(*) FILTER (WHERE is_calibrated) FROM sensor_readings;
```

## Counterexample

```sql
SELECT 1 FROM posts
WHERE EXISTS (
  SELECT 1 FROM topics WHERE topics.post_id = posts.id
  UNION ALL
  SELECT 1 FROM tags WHERE tags.post_id = posts.id
);
```

```sql
SELECT id FROM accounts WHERE id NOT IN (SELECT account_id FROM bans);
```

```sql
SELECT COUNT(*) > 0 AS has_orders FROM orders WHERE account_id = $1;
```

```sql
SELECT COUNT(is_calibrated) FROM sensor_readings;
```

## Foreign-key disjunctions with scoped replay

With `disjoint-target-or` enabled, migration replay can check a query on a
table with proven foreign keys even when a conditional migration leaves an
unrelated table uncertain. The check reports a warning about the limited
schema evidence.

In the fixture, a conditional column addition affects only `wind_notes`.
The first query is flagged because `kite_id` and `glider_id` reference
different tables, so reusing the same ID can match two different entities.
The second query passes because both columns reference `paper_kites`.
[Saved fixture](../../test-cases/rules/postgres-sql-shape-policy/fixture/scoped-replay)

```sql
SELECT id FROM public.flight_cards WHERE kite_id = $1 OR glider_id = $1;
SELECT id FROM public.flight_cards WHERE kite_id = $1 OR spare_kite_id = $1;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-sql-shape-policy.md).

## Rust SQLx

At max effort, configured Rust SQLx calls use the same prepared statement facts. Dynamic SQL cannot establish a violation.
