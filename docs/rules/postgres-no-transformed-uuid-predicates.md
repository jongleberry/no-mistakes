<!-- cspell:ignore uuidv nonnulls -->

# `postgres-no-transformed-uuid-predicates`

Embedded SQL is supported in JavaScript and TypeScript. At maximum effort,
configured drivers also support Rust, Python, C# and Swift.

## Why and when

An index on a UUID column stores UUID values. Casting the column or applying a
function changes the predicate operand, so it may no longer match an
ordinary UUID index expression. For UUIDv7 timestamps, compute a UUID range bound
before the query and compare the indexed column directly.

A scalar transform can be a residual filter after the same relation is already
anchored by an indexable key predicate. The rule allows this when a mandatory
`WHERE` or supported `JOIN ON` conjunct compares a bare leading primary-key,
unique-key, or valid non-partial B-tree index column with an independent value.
Equality, `= ANY(...)`, and range comparisons (including `BETWEEN`) qualify.
The anchor can use a different key column from the transformed UUID column.
For example:

```sql
SELECT * FROM accounts a
WHERE a.id = $1 AND fn_remaining_duration(a.token) > interval '0';

SELECT * FROM accounts
WHERE id >= $1 AND id < $2 AND uuid_extract_timestamp(id) >= $3;
```

A bare key on the newly joined side of an inner or left join also anchors that
relation for a later residual filter:

```sql
SELECT * FROM accounts e
LEFT JOIN accounts a ON a.id = e.token
LEFT JOIN accounts b ON b.id = e.token
WHERE num_nonnulls(a.id, b.id) = 1;
```

In a correlated subquery, a qualified outer UUID column is fixed for each
inner scan. For example, with a B-tree index on `parcels.depot`, the equality
in this query can narrow the scan before the function runs.

```sql
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels p WHERE p.depot = d.id AND eligible(p.id)
);
```

The inner key must resolve to a UUID in the catalog. The outer UUID can come
from another catalog table or an explicit record declaration such as
`jsonb_to_recordset($1) AS batch(k uuid)` preceding a `LATERAL` query.
An optional equality under `OR` or a local alias shadowing the outer table cannot prove
this bound. A function that checks a UUID property, such as its version, can
still be necessary after the scan is narrowed.

The anchor must belong to the same relation occurrence in the same query scope;
a different self-join alias, nested query, or separate statement cannot exempt
it. Unqualified references require a single known relation for this exemption.
Disjunctions, negations, self-dependent bounds, columns without indexes,
partial indexes, and non-leading index columns do not establish an anchor.
Bounds containing known row-variant builtins such as `gen_random_uuid()`,
`uuidv7()`, or `clock_timestamp()` also retain findings, including inside casts
or other functions. Compute such a value once and pass it as a bind when the
query should perform a fixed key lookup. Explicit `COLLATE` bounds do not qualify.
Index keys with catalog `orderingSupported: false` do not prove an anchor for
any comparison: this flag covers non-default operator classes and collations,
including cases whose equality may differ. An explicit backing index with
incompatible operators also prevents primary/unique constraint metadata from
establishing the anchor. Other compatible indexes can still establish it. An outer
join's key anchors only the newly joined relation. A cast on that key, such as
`LEFT JOIN accounts a ON a.id::text = e.email`, still reports. Without a bare
anchor, `WHERE uuid_extract_timestamp(id) >= $1` still reports: fix it by
computing UUID bounds and comparing the bare indexed key, then retain any
necessary timestamp check as a residual filter.

Enable this rule on application SQL when key lookups and range scans should use
their UUID indexes.

### Runtime-generated tables

[Declare a runtime table](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/README.md#runtime-generated-tables)
to use its template's column types. For example, if the template defines
`sensor_number bigint`, a cast of that column to text on a matching runtime
table clears the UUID check. The declaration leaves the generated table's
indexes unobserved. A transformed UUID predicate that needs index evidence
abstains with `unobserved-runtime-index-inventory`. For example, a declaration
alone cannot establish whether an index supports `reading_id::text = $1`.
Strict checks (the default `unanalyzable: report` / `unanalyzableSql: fail`)
report this missing evidence with `unobserved-runtime-index-inventory` and
suggest keeping the UUID column bare or supplying `schemaCatalogPath` or
`--connection-env` evidence for the generated table. A matching migration index
on the other side of a join leaves only its operational state unknown (emitting
the `unobserved-expression-index-state` warning instead of a strict finding)
only when the index has no explicit collation and uses either the default
operator class or explicit `pg_catalog.text_ops`. An explicit collation such as
`COLLATE "C"` or an unproven operator class such as `text_pattern_ops` leaves
the join's comparison semantics uncertain. The rule then reports
`unobserved-runtime-index-inventory`.
A join can use a bare
probe key only when the lookup value is independent of the probed row.
A separate mandatory equality in the same `ON` clause can supply that lookup.
For example, the second equality below can select rows from `b` before the
join evaluates `COALESCE` as a residual filter.

```sql
SELECT 1
FROM public.sensor_readings_202601 AS a
LEFT JOIN public.sensor_readings_202602 AS b
  ON b.reading_id = COALESCE(a.reading_id, md5(b.sensor_number::text)::uuid)
 AND b.reading_id = $1::uuid;
```

With only a runtime declaration for `b`, the rule abstains with
`unobserved-runtime-index-inventory`. Removing the second equality, putting
it under `OR`, binding a different alias or key, or reading the whole row
through `row_to_json(b.*)` leaves the finding on
`a.reading_id`. A resolved column from an outer query can supply the lookup
value because it is available before the join reads `b`.

A grouped `HAVING` cast
can still report a violation from the declared UUID type. A catalog or live
database can supply index evidence for the actual table. An undeclared relation
or an unresolved column still follows `unanalyzableSql`.

### Matching expression indexes

A transform can use an expression index when the complete comparison operand
matches its leading expression key on the same table and relation occurrence:

```sql
CREATE INDEX items_identity_idx ON items
  (((post_id, content_sha256, policy_revision)::item_identity));
SELECT * FROM items
WHERE (post_id, content_sha256, policy_revision)::item_identity
  = ($1, $2, $3)::item_identity;
```

A complete exemption uses a valid, ready, live, non-partial B-tree index with
supported ordering. When a matching migration-declared expression index lacks
observed state, the rule skips the finding and emits an `abstain` SQL verdict.
The comparison must match the entire cast or function operand against a literal
or bind bound. In a positive `WHERE` equality, qualified columns from an outer
query supply fixed values only when the opposite operand of that equality
reads a qualified column of the inner query. For example, with outer
`reefs r` and inner `corals c`, the equality
`(c.reef_id, c.hue)::reef_key = (r.id, r.hue)::reef_key` ties the indexed
expression on `c` to fixed values from `r`. The rule cannot prove the same
lookup for `(reef_id, hue)::reef_key = (r.id, r.hue)::reef_key` because an
unqualified name can resolve to an outer column.

A separate correlation such as
`i.post_id = r.id` cannot make `r.id::text = $1` an inner lookup. Comparing
that outer cast to a literal or another outer column also leaves it subject
to the rule. For example, an index on
`(post_id, content_sha256, policy_revision)::item_identity` supports this lookup:

```sql
SELECT r.id FROM requests r WHERE EXISTS (
  SELECT 1 FROM items i
  WHERE (i.post_id, i.content_sha256, i.policy_revision)::item_identity
      = (r.id, r.digest, r.revision)::item_identity
);
```

Replacing `r.revision` with `i.policy_revision` makes the bound depend on the
inner row, so the cast still reports. A same-level `JOIN` does not establish
an outer bound. Missing catalog columns leave the lookup unanalyzable.

Alias qualification can be resolved. `CAST(expr AS type)` and
`expr::type` match when the target type is the same, on both the query operand
and the catalog expression. Tuple order, identifier quoting, string values,
collations, and cast targets remain significant. Parentheses that change which
value is cast also remain significant: `CAST(a || b AS text)` matches
`(a || b)::text` and does not match `a || b::text`. Without an index on that
expression, `CAST(id AS text)` still reports. `CAST(NOT (x) AS boolean)` stays
grouped, so it does not match `NOT (x)::boolean`. A matching expression on
another table or another self-join occurrence provides no proof.
PostgreSQL's catalog spelling `ROW(a, b)` matches the equivalent implicit tuple
`(a, b)`. A one-field `ROW(column)` remains distinct from the scalar `(column)`:
an index on `ROW(post_id)::uuid_single` does not clear
`(post_id)::uuid_single = $1::uuid_single`.
A single proven constant or bind does clear the indexed form:

```sql
SELECT * FROM single_row_items
WHERE ROW(post_id)::uuid_single = ROW($1)::uuid_single;
```

A column, `NULL`, or a multi-field row that mixes a constant with a column does not:

```sql
SELECT * FROM single_row_items
WHERE ROW(post_id)::uuid_single = ROW(other_col)::uuid_single;
SELECT * FROM single_row_items
WHERE ROW(post_id)::uuid_single = ROW(NULL)::uuid_single;
SELECT * FROM single_row_items
WHERE ROW(post_id)::uuid_single = ROW($1, other_col)::uuid_single;
```

`NULL` is not a proven constant anywhere, not only inside `ROW`. The comparison is unknown, so it cannot show that an index satisfies the predicate. A plain comparison has the same bound:

```sql
SELECT * FROM single_row_items
WHERE post_id = NULL::uuid;
```

The UUID column there stays bare, and the statement stays clean. A named argument label, including legacy `name := value`, is not a column, so `make_interval(secs := $4)` does not by itself make the statement unanalyzable.

Parentheses that do not change operator grouping, tuple boundaries, or cast
targets are ignored on both the prepared query operand and the catalog
expression. `lower((id)::text)` matches an index on `lower(id::text)`, and
`((post_id), (content_sha256), (policy_revision))::item_identity` matches that
composite cast without the inner parentheses. A catalog expression with those
same redundant parentheses matches the unparenthesized query. Grouping that
changes the expression still reports: `lower((id::text) || 'x')` is not
`lower(id::text)`, `lower(id || label::text)` is not `lower((id || label)::text)`,
and `lower(id::text || (label || 'x'))` is not `lower(id::text || label || 'x')`.
`lower(CAST((id) AS text))` matches an index on `lower(id::text)`. An index
expression that does not parse, or whose printed form changes a token other
than parentheses, is compared as written.
Parentheses around `IS`, `BETWEEN`, `NOT`, and prefix operators other than
unary `+` and `-` stay when removing them would change grouping:
`(label IS NULL)::text` is not `label IS NULL::text`,
`(NOT label) = policy_revision` is not `NOT label = policy_revision`,
`id::text || (label BETWEEN 'a' AND 'z')` is not
`id::text || label BETWEEN 'a' AND 'z'`, and
`id::text || ((@ n) + 1)::text` is not `id::text || (@ n + 1)::text`.
Redundant parentheses inside `CASE`, `IS`, `BETWEEN`, `IN`, `COLLATE`, and
named arguments are ignored when they do not change grouping.
`lower(CASE WHEN (label = 'x') THEN (id)::text ELSE id::text END)` matches
`lower(CASE WHEN label = 'x' THEN id::text ELSE id::text END)`,
`lower(CASE (label) WHEN 'x' THEN id::text ELSE id::text END)` matches
`lower(CASE label WHEN 'x' THEN id::text ELSE id::text END)`,
`lower(label := (id)::text)` matches `lower(label := id::text)`,
`lower(CASE WHEN (label) IS NULL THEN id::text ELSE id::text END)` matches
`lower(CASE WHEN label IS NULL THEN id::text ELSE id::text END)`,
`lower(CASE WHEN (label) IS DISTINCT FROM ('x') THEN id::text ELSE id::text END)`
matches that `CASE` without the inner parentheses,
`lower(CASE WHEN (label = 'y') THEN (id)::text END)` matches
`lower(CASE WHEN label = 'y' THEN id::text END)`,
`lower(CASE WHEN label BETWEEN ('a') AND ('z') THEN id::text ELSE id::text END)`
matches that `CASE` without the bound parentheses,
`lower(CASE WHEN label IN (('a'), ('b')) THEN id::text ELSE id::text END)`
matches that `CASE` without the list parentheses, and
`lower(((id)::text) COLLATE "C")` matches `lower(id::text COLLATE "C")`.
A keyword cast and `::` share precedence, so
`lower((CAST(id AS text)) || label || 'x')` matches
`lower(id::text || label || 'x')`.
Grouping that is still required stays:
`lower((id::text || 'x') COLLATE "C")` is not
`lower(id::text || 'x' COLLATE "C")`,
`lower(CASE WHEN (label = 'a' OR label = 'b') IS NULL THEN id::text ELSE id::text END)`
is not
`lower(CASE WHEN label = 'a' OR label = 'b' IS NULL THEN id::text ELSE id::text END)`,
`lower(CASE WHEN label BETWEEN (label = 'a' OR label = 'b') AND 'z' THEN id::text
ELSE id::text END)` is not that `BETWEEN` without the bound parentheses, and
`lower(CASE WHEN (label = 'a' OR label = 'b') IN ('a') THEN id::text ELSE id::text END)`
is not that `IN` without the left parentheses.

In `WHERE` and `JOIN ON`, comparisons combined with `AND` or `OR` can establish
this proof; a comparison inside `NOT` or `CASE` cannot.
Recorded interpolation positions in configured trusted SQL templates can also
prove bind bounds, including one recovered value inside `ROW(${value})`. An
authored `sql_placeholder_0` column is still a column.
An index on `lower(id::text)` proves `lower(CAST(id AS text)) = $1`. It does
not exempt `lower(id::text) || 'suffix'`, `lower(CAST(id AS uuid))`, or
`lower(CAST(id AS text) COLLATE "C")`.
See PostgreSQL's [expression-index documentation](https://www.postgresql.org/docs/current/indexes-expressional.html).

### Outer-join row filters

After applying proven bare-key anchors and other catalog-backed exemptions,
the rule classifies a remaining qualified, multi-relation `num_nonnulls(...) = 1`
filter in `WHERE` as unanalyzable when at least one referenced relation is
null-extended by an outer join. For example:

```sql
SELECT * FROM a
LEFT JOIN b ON b.link = a.id
LEFT JOIN c ON c.link = a.id
WHERE num_nonnulls(COALESCE(a.id, b.id), c.id) = 1;
```

Parentheses that group a join do not hide its null-extended side:

```sql
SELECT * FROM (a LEFT JOIN b ON b.link = a.id)
WHERE num_nonnulls(a.id, b.id) = 1;
```

A grouped `RIGHT JOIN` or `FULL JOIN` uses the same classification, including
when that join is nested inside another join. A grouped `INNER JOIN` has no
null-extended side, so the same `num_nonnulls` comparison remains a finding.
An independent driving predicate such as `a.id::text = $1` still reports when
it is written next to the grouped outer join. An aliased join group, written
`(a LEFT JOIN b ON b.link = a.id) AS pair`, stays unresolved and does not
receive this residual classification until relation and column identity
through the alias can be proven. A grouped join to a subquery keeps the
finding on each catalog-resolved UUID column.

The classification reason is `outer-join-residual-filter`: the rule cannot prove
which table's access path the joined-row filter drives. Visible output follows
the effective `unanalyzableSql` policy:

| Policy | Output |
| --- | --- |
| `advise` | A non-failing `outer-join-residual-filter` advisory |
| `ignore` | No finding and no advisory |
| `fail` | An unanalyzable-predicate finding |

With no rule or shared analysis-policy override, the default is `fail`/`report`.
The example configuration at the top of this page explicitly selects `ignore`,
so a newly unanalyzable filter is silent under that configuration. Use
`unanalyzableSql: advise` to request its advisory. `check --include-sql-verdicts`
exposes the `abstain` status and residual reason even when `ignore` suppresses
visible diagnostics.

The same policy applies to statically recovered TS embedded queries starting
from `unnest($1::uuid[]) AS src(id)` with eight `LEFT JOIN`s and a nested
`COALESCE` inside `num_nonnulls`. Neither the function source nor the nested call
alone suppresses the advisory. Proven anchors can instead clear every transformed
column before this classification, which also produces no diagnostic.

A separate driving conjunct such as `a.id::text = $1` still reports,
as does the null-rejecting `b.id::text = $1`. Inner joins, single-relation
transforms, other functions, and other comparisons do not get this abstention.
PostgreSQL explains the distinction between outer-join `ON` and `WHERE`
conditions in [table expressions](https://www.postgresql.org/docs/current/queries-table-expressions.html).

## What it catches/requires

The rule reports a cast or scalar function call applied to a
catalog-resolved UUID column when that transformed column is an operand of a
comparison in `WHERE`, `JOIN ON`, or `HAVING`. It covers UUID primary keys,
foreign keys, unique keys, and ordinary UUID columns, including columns with
plain indexes. The catalog's column type determines the scope; a conventional
name such as `id` does not.

Each transformed expression produces one finding listing all affected UUID
columns. For example, `COALESCE(a.id, b.id) = $1` reports once with both
catalog-qualified columns in the message and a comma-separated `target`.
Nested scalar calls belong to their outer transformed expression;
`num_nonnulls(COALESCE(a.id, b.id)) = 1` also reports once. Separate
expressions remain separate sites, including on the same line. Repeated
references to the same column appear once in the column list. The finding
uses the earliest remaining affected column's source location after attribution; otherwise identical findings
on the same line include their SQL expression positions to distinguish the sites.
When those positions and origins also match, a local `site 1`, `site 2` ordinal
distinguishes them. These labels stay stable when unrelated SQL inputs or verdict
reporting are enabled.
Single-column messages and targets keep their existing shape.

A cast of a row constructor containing UUID columns also reports, for example
`(a.id, a.token)::pair = (b.id, b.token)::pair` or
`CAST(ROW(id, email) AS pair) = $1`. The message identifies the row cast and
lists the affected UUID columns; it does not describe the cast as applied
directly to each column.

Repeated evaluations of one physical expression combine their affected UUID
columns. Repeating that helper expression twice within one executed SQL query
produces two findings. Optional earlier helper calls do not
shift the identity of later expressions. Parameterized casts such as
`CAST(id AS varchar(36))`, `CAST(id AS character varying(36))`, and
`id::varchar(36)` retain their distinct cast sites
even when a helper supplies the same column to both casts. Keep the column bare
and cast the parameter instead.

The rule checks which operand contains the UUID column. Casting a parameter to
UUID or computing a bound on the other side of a comparison to a bare UUID
column is allowed. For example, `id >= fn_min_child_uuidv7($1)` leaves the
indexed column bare. Aggregate results such as `COUNT(DISTINCT id)`, `MIN(id)`,
`MAX(id)`, and `ARRAY_AGG(id)` are also allowed: they compute aggregate values
from rows rather than applying a scalar transformation to the UUID operand of
the comparison. A transformed column used only in the `SELECT` list is allowed
because it does not constrain the scan. A schema-qualified custom scalar
function such as `app.min(id)` remains reportable; matching an aggregate's
name does not establish that it is a built-in aggregate.

Aggregate value inputs are outside the row-lookup predicate: even
`COUNT(id::text)` compares a count rather than the UUID column. Aggregate
`FILTER` conditions are still predicates, so a transformation such as
`COUNT(id) FILTER (WHERE id::text = $1)` is reported at the cast.

A cast or function around a boolean comparison result leaves its UUID operands
bare and is allowed. Transformations inside that comparison remain checked.

For positive equality conjuncts in `JOIN`, `INNER JOIN`, and `LEFT JOIN`,
the newly joined relation is the probed side.
A catalog-backed bare qualified UUID key such as `root.id = COALESCE(c.account_id, c.id)`
allows the transform on preceding driving relations. Reversing the equality
operands is also allowed. `COALESCE(root.id, c.id) = c.account_id` still
transforms the probed key and is reported. Missing probe tables or columns,
non-UUID probe columns, unknown owners, unqualified keys,
non-equality comparisons, negated or disjunctive equalities, and transforms
on both sides retain findings. `RIGHT JOIN`, `FULL JOIN`, and other unsupported
join directions also retain findings because their probe direction is not proven.
A qualified probe must also match the resolved catalog relation's schema identity.
A schema-less catalog's bare table key cannot prove a qualified probe; an exact
qualified key or the catalog's explicit matching schema can establish that identity.

The bare probe key may belong to a view when its output column maps through
a direct bare projection to a base-table catalog UUID column. Renamed
projections and plain wildcard projections are supported. When the catalog
records explicit `views.<name>.columns` metadata (such as from `postgres
catalog`), recorded `dataType` supplies output column UUID types even for
computed or wildcard view outputs compared against another probe column,
while using the view column itself as the bare probe key still requires a direct
bare base-table projection in `view.definition`. A view may join other
tables, views, or lateral subqueries when the projected key explicitly names its
base-table owner, such as `a.id` or `a.*`. Unqualified columns and `*` in joined
views do not establish ownership; conflicting relation aliases also remain
unproven. Joining another view does not require resolving columns through it.
Computed, missing, ambiguous, recursive, or chained view columns still do not
serve as bare probe keys, so their driving transforms remain reported.

`IS DISTINCT FROM` and `IS NOT DISTINCT FROM` also allow a transformed
comparison value opposite a catalog-backed bare UUID column, including
`WHERE id IS DISTINCT FROM COALESCE(token, id)`. A transformed UUID operand
compared against a parameter or another transformed operand remains reported.

`IS NULL` and `IS NOT NULL` test whether a value is null rather than probing a UUID value.
Scalar transformations used only to compute that null-tested value are allowed.
Nested predicates remain checked, including CASE conditions, aggregate FILTER
conditions, and
`COALESCE(id::text = $1, false) IS NOT NULL`.

A mandatory bare indexed-key predicate exempts a transformed residual on the
same relation, including a sibling `COALESCE` predicate in a query with `LIMIT 1`.
Without that anchor, the transformed predicate remains reported. For COALESCE,
first narrow rows by a bare indexed or primary key, then retain the residual
filter when needed. A limit alone does not establish an indexed access path.

When migrations are configured but prove no table, and no selected file declares
one, the rule reports once that UUID column types were not checked. A wrong folder name
would otherwise give a run that looks clean and checked nothing against a table.

## Valid example

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "users": {
      "columns": { "id": { "dataType": "uuid" } },
      "primaryKey": { "definition": "PRIMARY KEY (id)", "columns": ["id"] }
    },
    "sessions": {
      "columns": { "user_id": { "dataType": "uuid" } },
      "foreignKeys": {
        "sessions_user_id_fkey": {
          "columns": ["user_id"],
          "referencedTable": "users",
          "referencedColumns": ["id"]
        }
      }
    }
  },
  "views": {},
  "functions": {}
}
```

```sql
-- db/queries.sql
-- The indexed key remains bare; casts and bounds are on the parameter side.
SELECT id FROM users WHERE id = $1::uuid;
SELECT id FROM users WHERE id >= uuidv7_lower_bound($1);
-- A computed bound on the other operand leaves the UUID column bare.
SELECT id FROM users WHERE id >= fn_min_child_uuidv7($1);
-- The bare primary key anchors the residual; LIMIT is optional.
SELECT id FROM users WHERE id = $1 AND COALESCE(id, $2) = $3 LIMIT 1;

-- Null tests and comparison values leave UUID value probes bare.
SELECT id FROM users WHERE COALESCE(id, id) IS NOT NULL;
SELECT id FROM users WHERE COALESCE(id, id) IS NULL;
SELECT id FROM users WHERE id IS DISTINCT FROM COALESCE(id, id);
SELECT id FROM users WHERE id IS NOT DISTINCT FROM COALESCE(id, id);

-- A projection can derive a timestamp without wrapping a predicate key.
SELECT uuid_extract_timestamp(id) FROM users WHERE id = $1;

-- Wrapping a comparison result does not transform its UUID operand.
SELECT id FROM users WHERE CAST(id = $1 AS boolean);
SELECT id FROM users WHERE COALESCE(id = $1, false);

-- Aggregate results operate on the group result, not as scalar wrappers on
-- the UUID column operand of a row comparison.
SELECT COUNT(DISTINCT id) FROM users HAVING COUNT(DISTINCT id) >= 2;
SELECT MIN(id) FROM users HAVING MIN(id) >= $1::uuid;
SELECT MAX(id) FROM users HAVING MAX(id) < $2::uuid;
SELECT COUNT(*) FROM users HAVING cardinality(ARRAY_AGG(id)) >= 2;
SELECT COUNT(*) FROM users HAVING COUNT(id::text) >= 2;
SELECT COUNT(*) FROM users HAVING lower(MIN(id)::text) = $1;
```

## Counterexample

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "users": {
      "columns": { "id": { "dataType": "uuid" } },
      "primaryKey": { "definition": "PRIMARY KEY (id)", "columns": ["id"] }
    },
    "sessions": {
      "columns": { "user_id": { "dataType": "uuid" } },
      "foreignKeys": {
        "sessions_user_id_fkey": {
          "columns": ["user_id"],
          "referencedTable": "users",
          "referencedColumns": ["id"]
        }
      }
    }
  },
  "views": {},
  "functions": {}
}
```

```sql
-- db/queries.sql
SELECT id FROM users WHERE id::text = $1;
SELECT id FROM users WHERE CAST(id AS text) = $1;
SELECT id FROM users WHERE uuid_extract_timestamp(id) >= $1;
SELECT id FROM users WHERE COALESCE(id, id) IS DISTINCT FROM $1;
SELECT id FROM users WHERE COALESCE(id, id) IS NOT DISTINCT FROM $1;
SELECT id FROM users WHERE COALESCE(id::text = $1, false) IS NOT NULL;

SELECT s.id
FROM sessions s
JOIN users u ON s.user_id::text = u.id::text;

SELECT user_id, count(*) FROM sessions
GROUP BY user_id
HAVING uuid_extract_timestamp(user_id) > $1;

-- FILTER still compares a transformed UUID column in its row predicate.
SELECT COUNT(*) FROM users
HAVING COUNT(id) FILTER (WHERE id::text = $1) >= 2;
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-no-transformed-uuid-predicates.md).
