# `postgres-required-predicates`

Embedded SQL is supported in JavaScript and TypeScript, and in Rust
with the configured SQLx driver at maximum effort.

## Why and when

Configured Rust SQLx literals use the same statement checks as SQL files.
Dynamic SQL and unrelated functions named `query` cannot establish a violation.

Use this rule when some relations are unsafe to scan unbound (deleted rows,
unpublished rows, a required tenant column, or a partition key the planner
must see) and every SELECT, UPDATE, DELETE, and INSERT…SELECT must constrain
those columns.

## Matching reads by key

A lookup by ID can return a record that has no corresponding visibility row.
A key match requirement checks the relation behind each alias and the columns
on both sides of an equality. For example, the first query proves a match
between `records.id` and `visibility.record_id`. The second can return records
without a match.

```sql
SELECT r.id FROM records r
WHERE EXISTS (SELECT 1 FROM visibility v WHERE v.record_id = r.id);

SELECT r.id FROM records r LEFT JOIN visibility v ON v.record_id = r.id;
```

A mandatory inner join or WHERE equality also proves the match. Either operand
order works. A comparison in the SELECT list, a negated EXISTS, or an optional
branch of an OR leaves the read unguarded. Each alias and UNION branch needs
its own proof. The rule follows referenced CTEs and reads in modifying CTEs,
including INSERT inputs. Reads inside `CREATE TABLE AS`, ordinary and
materialized view definitions, `COPY (query) TO`, and cursor declarations are
checked too. A contained query the rule cannot project is unanalyzable. Pure
write targets are exempt.

A bare table name matches a configured schema-qualified name and vice versa.
The [Node API](../node-api.md) can judge selected SQL variants with the same
read selection and proof. This lets callers protect one variant without
excluding all executions in its file.

Two explicit schemas must agree. A correlated EXISTS must need a matching
input row. For example, `SELECT count(*)` without GROUP BY returns a row
even for zero matches. The rule treats such proofs and incomplete queries
as unanalyzable, including when the projection found no source table.

## Filtering the winning row

A required `retired_at IS NULL` can apply **after** `LIMIT 1`. This query keeps
a player only when the highest scoring badge is live.

```sql
SELECT p.id FROM players p
WHERE (SELECT b.retired_at IS NULL FROM badges b
       WHERE b.player = p.id ORDER BY b.points DESC LIMIT 1);
```

Moving the test into the inner WHERE can let a lower scoring live badge
replace a retired winner. Keep the test on the chosen row. A scalar result
must be a required filter. A LATERAL query can expose the boolean as
`live` for `WHERE best.live`, or expose the column for
`WHERE best.retired_at IS NULL` on an inner or cross join. Selecting the
value, testing it under OR or NOT, or checking EXISTS does not prove the
predicate. A LEFT JOIN's ON clause alone cannot reject the player.

## A guarded LEFT JOIN

A loan can return a book only if that book passes the withdrawal test.
Here `books.id` is a primary key, `loans.kind` is an enum, and a validated
`CHECK (kind = 'print' OR book IS NULL)` rules out a book on the map arm.

```sql
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x
              WHERE x.id = l.book AND x.withdrawn IS NULL)
   OR l.kind = 'map';
```

Without the CHECK, a map could return a withdrawn book. A CHECK marked
`NOT VALID` leaves old rows unchecked. Matching a different key, or making
the null test optional inside the EXISTS, also leaves the read unguarded.

Separate tests can protect the same book. With a primary key on `books.id`,
both lookups below identify the joined row, so together they exclude withdrawn
and replaced books.

```sql
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.withdrawn IS NULL)
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.replaced_by IS NULL);
```

The tests can also appear in the join's `ON` clause or include a direct
`b.replaced_by IS NULL`. Each required column needs its own proof. Repeating
the withdrawal test or checking a different book leaves replacement unchecked.

If the rule has no catalog, it cannot verify the key and CHECK. It reports
the read as unproven when one arm checks the joined row and the other arms
use distinct values of the same discriminator and look up other tables
through different keys. An unguarded alternative still produces a finding.

## Correlated subqueries on physical tables

The rule can now report an unproven predicate on a physical table as well as
a declared runtime table. Suppose `events(id, tenant_id)` requires a constraint
on `tenant_id` and `accounts` has only `account_id`.

```sql
SELECT e.id FROM events AS e(id, owner)
WHERE e.owner IN (SELECT owner FROM accounts);
```

The alias list renames `tenant_id` to `owner`. Since `accounts` has no `owner`,
PostgreSQL resolves the inner `owner` to the outer `e.owner`. If `accounts`
has any rows, every non-null tenant matches. The subquery supplies no
independent constraint.

The following query passes because the inner table supplies the account IDs.

```sql
SELECT e.id FROM events AS e(id, owner)
WHERE e.owner IN (SELECT a.account_id FROM accounts AS a);
```

## What it catches/requires

A standalone `TABLE topics` reads `topics` without a predicate and is checked
like `SELECT * FROM topics`. Each statement reports its own source line.

A PL/pgSQL `DO` block can contain reads that the rule cannot project, such as
a cursor query over a table. Those reads retain an unanalyzable diagnostic
even when the block also contains a query the rule can check.

Existing configurations can report additional missing filters. For example,
`WHERE NOT (deleted_at IS NULL)` selects rows with a deletion timestamp, and
`WHERE note = 'deleted_at IS NULL'` compares text. Neither guarantees that
`deleted_at` is null. A filter on `archive.items.deleted_at` can satisfy a
requirement on bare `items` only when the catalog resolves both names to the
same table through an exact qualified key or a matching declared schema.

For a simple unqualified `column IS NULL` requirement, each occurrence of
the configured table must have that filter. In a join, qualify the column
with its table alias so ownership is clear. For example, `r.deleted_at IS NULL`
cannot satisfy a requirement on `items i`. Likewise, `i.deleted_at IS NULL OR
$1` allows deleted rows through. A filter such as `i.deleted_at IS NULL AND
(i.active OR $1)` guarantees the predicate.

Other `relations[].require` entries match WHERE/JOIN SQL as case-insensitive,
whitespace-normalized substrings.

`require` applies to SELECT, UPDATE and DELETE, because an unfiltered write
reaches the rows the predicate guards. Table names match as they do for
`requireColumns`, so `posts` and `public.posts` are one table.

Restores, purges and job claims are right in too many spellings to judge one by
one. So for an entry that tests a column's null or boolean state (`col IS NULL`,
`col = false`, `col IS FALSE`, `NOT col`), an `UPDATE` or `DELETE` is reported
only when its statement never names the column: not in `SET`, `WHERE`, a
subquery or a `WITH` item. Naming the column shows that the author had those
rows in mind. The cost is that a write that names it and still reaches the wrong
rows passes. Any other entry, such as `status = 'ready'`, needs its text in the
write's own `WHERE` or `JOIN ON`. `ON CONFLICT DO UPDATE` is not checked.

```sql
-- Reported: nothing in the statement knows about deleted rows.
UPDATE posts SET title = $2 WHERE id = $1;
DELETE FROM posts WHERE id = $1;

-- Clear: a restore, and a claim whose subquery has the predicate.
UPDATE posts SET deleted_at = NULL WHERE id = $1;
UPDATE posts SET locked_at = now()
WHERE id IN (SELECT id FROM posts WHERE deleted_at IS NULL LIMIT 10);
```

In a `SELECT`, an equality never satisfies a `require: ["col IS NULL"]` entry. `col = $1`,
`col IN (...)`, and `col = ANY(...)` match only rows where `col` is not NULL,
which are exactly the rows `col IS NULL` excludes (for example soft-deleted or
archived rows), so accepting them would let a query read the guarded rows.
The finding stays, and its message points at the fix: if the query
intentionally reads those rows (the inverse of the live-row filter), use
`requireColumns: [col]` (any equality or comparison constrains the column) in
place of the `IS NULL` text, or suppress that statement with a reason.

`relations[].requireColumns` applies to every base-table instance in SELECT
(including subqueries and CTE bodies), UPDATE, DELETE, and the SELECT of
`INSERT … SELECT`. Supported `TABLE` set-operation arms count as reads of
their named relation, including nested queries in UPDATE and DELETE expressions;
for example, `SELECT id FROM safe UNION ALL TABLE topics`
still requires configured predicates on `topics`. A column counts as constrained
when a top-level AND
conjunct is an equality, comparison, `IN`, `= ANY`, or `BETWEEN` on that
column. Self-referential `IN` lists do not constrain a column. `OR` counts only when every branch constrains it. `IS NULL`,
`IS NOT NULL`, `<>`, and `LIKE` do not. Before catalog resolution,
determinable derived-table projections and declared positional aliases can
prove that a bare column in a top-level WHERE predicate belongs to a peer FROM
item. A predicate with that ownership is not unknown-owner uncertainty; bare
JOIN ... ON columns remain conservative. An `UNNEST` output built only from
constant or parameter array expressions is independent, so a qualified
equality against it can constrain the required column. Row references and
opaque expressions in the array inputs keep the output row-dependent, and a
comparison whose other side may be row-dependent, such as a lateral output,
remains uncertain. Otherwise an
unqualified name in a join counts only when the schema catalog shows no other
FROM relation has that column.
`requireColumns` matches identifiers case-sensitively: write lowercase names
unquoted (such as `key`) and mixed-case or uppercase names double-quoted (such
as `'"Key"'` or `'"tenantId"'`). Unquoted entries containing uppercase letters
(such as `tenantId`) fail configuration validation instead of silently folding
to lowercase. Names containing punctuation or spaces also require SQL
identifier quotes, even when the name is lowercase. To continue requiring the
column declared as `"tenant.id"`, change the YAML list entry from
`'tenant.id'` to `'"tenant.id"'`.

`partitionKeys: require` checks each instance whose catalog table is a
partitioned table. Every column of the partition key must be constrained;
a column keeps that role with a `COLLATE` or operator class, as in
`name COLLATE "C" text_pattern_ops`.
The rule skips the partition-key requirement for range-partitioned tables
whose only direct child is known to be a `DEFAULT` leaf. With one leaf there
are no sibling partitions to prune. Migration replay derives this
from declared partitions, and a saved catalog supplies it as
`physicalPartition.defaultLeafOnly`. Explicit `relations` requirements still apply.
If a conditional commit or rollback can leave a range child in place, replay
cannot prove the exemption. The check warns about the uncertain layout and
still reports reads that omit a known partition key.

After upgrading, remove any `allow` entry that covered only an expression
partition key on a now-exempt table. The rule reports that allowance as stale.
After regenerating a catalog, run `check` with
`reportUnusedDisableDirectives: report`. An inline directive whose only
finding was cleared by the DEFAULT-leaf exemption now fails the check with
`unused-disable-directive`. Remove the directive once the audit confirms
it no longer suppresses a finding.

Expression partition keys are not guessed from queries: the rule reports one
catalog finding for that table, while column elements in a mixed key still require predicates. Missing partition keys produce a catalog finding. Tables in `partitionKeyExemptions` are
skipped. An exemption for a table that is not a partitioned catalog table is
stale. A relation may set `requireColumns` without `require`. MERGE is out of
scope.

When migrations are configured but prove no table, and no selected file declares
one, the rule reports once that partition keys were not checked. A wrong folder name
would otherwise give a run that looks clean and checked nothing against a table.

## Valid example

This catalog makes `events.account_id` a partition key; `orders.account_id`
is required by `relations` and `topics` needs the textual predicate:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "topics": {
      "columns": {
        "id": {"dataType": "uuid"},
        "parent_id": {"dataType": "uuid", "nullable": true}
      }
    },
    "events": {
      "relationKind": "partitioned table",
      "physicalPartition": {"key": "RANGE (account_id)"},
      "columns": {
        "id": {"dataType": "uuid"},
        "account_id": {"dataType": "uuid"},
        "kind": {"dataType": "text"}
      }
    },
    "orders": {
      "columns": {
        "id": {"dataType": "uuid"},
        "account_id": {"dataType": "uuid"},
        "status": {"dataType": "text"}
      }
    }
  }
}
```

```sql
-- db/queries.sql
SELECT id FROM topics WHERE parent_id IS NOT NULL AND id = $1;
SELECT id FROM events WHERE account_id = $1;
SELECT id FROM events WHERE account_id = ANY($1::uuid[]) AND kind = 'login';
UPDATE orders SET status = 'paid' WHERE account_id = $1 AND id = $2;
```

Parenthesized joins follow the same rules as top-level joins. An alias on
the result takes effect after the join's own `ON` condition.

For `requireColumns`, an inner join on
`(r.tenant_id, r.id) = (o.tenant_id, o.id)` constrains `r.tenant_id` just
as the two scalar equalities joined by `AND` do. Either operand can come
first. The rule pairs equal-length tuples by position and credits only
same-named columns qualified by distinct, identifiable sources on opposite
sides. Swapping just the right columns loses that proof. This applies to
direct equality and `AND` conjuncts, excluding outer joins, disjunctions
and other comparison operators.

`INNER JOIN` `ON` predicates constrain both sides. Outer-join `ON` predicates count only for the non-preserved side; `FULL JOIN` does not constrain either side.
A schema-qualified `public.events` matches `events`. A CTE named `events` is
not the partitioned table. Quoted CTE and column names preserve their case; all sibling recursive CTE names are visible inside every body. Non-recursive bodies see only earlier CTE aliases; schema-qualified physical relations remain checked. Nested reads in query expressions, VALUES, RETURNING, and data-modifying CTEs are checked.

## Counterexample

Use the same catalog to check all three requirements:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "topics": {
      "columns": {
        "id": {"dataType": "uuid"},
        "parent_id": {"dataType": "uuid", "nullable": true}
      }
    },
    "events": {
      "relationKind": "partitioned table",
      "physicalPartition": {"key": "RANGE (account_id)"},
      "columns": {
        "id": {"dataType": "uuid"},
        "account_id": {"dataType": "uuid"},
        "kind": {"dataType": "text"}
      }
    },
    "orders": {
      "columns": {
        "id": {"dataType": "uuid"},
        "account_id": {"dataType": "uuid"},
        "status": {"dataType": "text"}
      }
    }
  }
}
```

```sql
-- db/queries.sql
SELECT id FROM topics WHERE id = $1;
SELECT id FROM events WHERE kind = 'login';
DELETE FROM orders WHERE id = $1;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-required-predicates.md).
