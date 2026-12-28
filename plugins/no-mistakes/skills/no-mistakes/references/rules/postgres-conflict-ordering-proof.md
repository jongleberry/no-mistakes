# Conflict Ordering Proof

## What it catches

For a potentially multi-row `INSERT … SELECT … ON CONFLICT`, the rule:

1. rejects `ON CONFLICT DO NOTHING` when its target is omitted, because no one
   arbiter can be selected;
2. resolves the column/expression target plus an optional partial-index
   predicate against valid, ready btree unique indexes in the catalog;
3. rejects an unresolved or differently ordered set of inferred indexes;
4. requires the written conflict target itself to match the selected catalog key
   sequence; and
5. requires the source `ORDER BY` to begin with that same key sequence after
   mapping inserted columns to their `SELECT` expressions.

The comparison parses SQL expressions: for example, an index key
`lower(category_text)` maps to `lower(input.category_text)` without treating
`lower` as a column. It also resolves a top-level `SELECT` alias, so
`SELECT input.id AS conflict_id ... ORDER BY conflict_id` is accepted. Only an
exact normalized partial-index predicate is accepted; logical implication is
deliberately not guessed. Normalization ignores case, whitespace and redundant
parentheses around `AND`/`OR` operands, so `deleted_at IS NULL AND kind IS NOT NULL`
matches the catalog's `((deleted_at IS NULL) AND (kind IS NOT NULL))`. Parentheses that
change precedence, such as `a AND (b OR c)`, and the order of conjuncts stay significant.

### Single-row sources and constant keys

A source that provably yields at most one row has no second writer order to disagree
with, so it needs no `ORDER BY`. `FETCH FIRST 1 ROW WITH TIES` does not prove
one row because tied rows can all be returned. The rule accepts only these shapes:

- a `SELECT` without `FROM` whose select list holds literals, bound parameters, casts,
  scalar subqueries and a short list of scalar functions (`lower`, `upper`, `coalesce`,
  `nullif`, `concat`, `now`, `current_timestamp`, `gen_random_uuid`, ...). A `${...}`
  interpolation in a recovered template literal counts as a bound parameter, but only at
  a recovered position: a user-authored identifier spelled `sql_placeholder_1` is a column.
  A `WHERE` clause never changes this. A set-returning function such as
  `unnest` or `generate_series` can expand it, so it is not single-row;
- a `SELECT` from one plain table, or several plain tables combined only with `JOIN` /
  `INNER JOIN ... ON`, `CROSS JOIN`, or comma joins (no outer join, `USING`,
  column-list alias, `GROUPING SETS`/`CUBE`/`ROLLUP`, or table function), where top-level
  `AND` equalities in `WHERE` or inner-join `ON` pin every column of one catalog unique key
  (valid, ready, live, immediate, non-partial) on every table — either directly to a literal or
  bound parameter, or to a column of another table proven to hold a single value (iterated to a
  fixed point). Unqualified column names count only in a single-table `FROM`; joined tables must
  qualify their columns. For an ordinary table with catalog-recorded `INHERITS` descendants
  (`hasDescendants: true` or a child's `inheritedFrom`), unique-key single-row proofs require
  `FROM ONLY`; declaratively partitioned parents (`PARTITION BY`) keep their key proofs, and
  catalogs that omit descendant metadata (`hasDescendants` absent, as in `--coverage ordering`)
  stay silent under the existing `Ordering` contract;
- a nonrecursive CTE or chain of CTEs, including materialized reads and inner or cross
  joins of bounded inputs. Each read needs its own proof. A CTE cannot borrow a key
  from a table of the same name. A singleton `IN` fixes a key only when its item
  is a literal or a parameter written in SQL, such as `IN ('a')` or `IN ($1)`.
  A recovered interpolation like `IN (${ids})` can expand to multiple items.
  A cast on a bound value can fix a key. `= ANY($1)`, a cast on the key, and `IS NOT DISTINCT FROM` on a
  nullable unique column do not establish the bound;
- `INSERT ... RETURNING` fed by one `VALUES` row or a bounded query, and
  `UPDATE` or `DELETE ... RETURNING` with a complete target key fixed in `WHERE`.
  Qualify target columns when using `FROM` or `USING`. A key equated to a varying
  input column can identify many targets;
- a narrow `UNION ALL` of two bounded reads when the first requires a non-null
  column of a materialized one-row CTE and the second reads an update that
  requires an inserted row from `SELECT ... WHERE EXISTS` testing that same
  column for null in the same CTE. Two one-row branches alone can emit two rows;
- a literal `LIMIT 0`/`LIMIT 1`, `FETCH FIRST [1] ROW ONLY`, or
  `FETCH FIRST 0 ROWS WITH TIES` (which returns no rows).

Anything else, including outer joins (`LEFT`/`RIGHT`/`FULL JOIN`), `OR` filters in `WHERE` or
`ON`, non-unique join columns, partial unique indexes, a partly pinned composite key, and
`LIMIT $1`, stays multi-row and fail-closed. A positional `ORDER BY 1, 2` maps to the select list. A plain `SELECT *` or
matching `alias.*` over a single `unnest(...)` call whose arguments are all
one-dimensional scalar arrays (explicit built-in array casts or non-empty
scalar `ARRAY[...]` literals), without `WITH ORDINALITY` or typed/excess/duplicate
alias columns, expands to those argument positions so `ORDER BY` is checked
against the catalog key order. Single-argument `pg_catalog.unnest(...)` is
accepted the same way. Wrong or missing orders remain ordinary violations
(`noncanonical-order` / `missing-canonical-order`), and a target column count
that differs from the `unnest` argument count stays `unresolved-source-order`.
Any other wildcard (joins, comma sources, plain tables, multi-dimensional,
untyped, or custom-type arrays, `WITH ORDINALITY`, or mismatched aliases)
cannot be expanded and follows `unanalyzableSql` (`unanalyzable-sql` under
`fail`/`report`, an advisory under `advise`, omitted under `ignore`). A key that is a literal or bound parameter is the same in every row, so the
`ORDER BY` may include it or omit it; the remaining keys must still lead in catalog order.
This covers a `${...}` placeholder in a recovered template literal, bare or cast, but only
at a recovered position. An arbiter column that the `INSERT` column list omits takes its
default, the same in every row, so it is a constant key too; the statement still needs an
explicit column list over a direct `SELECT`. A bare `ORDER BY` column such as `order_id` matches
the qualified select expression `input.order_id` when exactly one relation in `FROM` can supply
it: the only relation, or the only one that declares the name in its alias column list
(`unnest(...) AS input(order_id)`). A name that two relations declare, or that a plain table
might supply, stays unmatched and is reported.
