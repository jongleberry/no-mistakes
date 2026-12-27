# `postgres-grouping-not-aggregation`

Embedded SQL is supported in JavaScript and TypeScript, and in Rust
with the configured SQLx driver at maximum effort.

## Why and when

Use this opt-in advisory when reviewing grouping used to repair duplicate input
or test existence. Unnecessary grouping can add a sort or hash aggregation and
hide a direct `EXISTS` or `NOT EXISTS` filter. Compare plans and benchmarks before
rewriting: a proven faster grouped query can use a normal suppression.

This rule cannot fail a run. Findings appear in `advisories`, including when
severity is omitted. Only explicit `severity: advisory` is accepted; `error`,
`fail`, and `options.fail` are rejected. Configuration errors remain errors.
This also applies to SQL diagnostic policy: query rewrites need review
and benchmarks, and an incomplete SQL proof does not justify a failing finding.

## What it catches

The five stable message codes are carried in each finding's `target` field.
Consumers can filter advisory records by `rule` and `target` to select one shape.
Messages include a column to distinguish separate SELECT sites on one source line.
For embedded SQL, this is the source column when provenance is available.
This does not add a separate severity or suppression syntax per shape.

All shapes require catalog evidence from `schemaCatalogPath` or a live
connection (`check --connection-env <NAME>` or the Node API `connectionEnv`).
With neither configured, the rule stays silent for every shape (when a
migration scope is also absent, omitting `schemaCatalogPath` is valid and the
rule stays silent offline). It uses primary keys, unique constraints,
and unique indexes. Partial indexes require an exact normalized predicate
conjunct in the query (with the supported equality/non-null evidence); this is
not a general predicate-implication solver. For example, `WHERE deleted_at IS
NULL` can prove that partial predicate, while `WHERE deleted_at IS NULL OR
other_condition` cannot. Unknown relations, ambiguous ownership, incomplete SQL,
and unsupported expressions are left silent when the necessary proof is unavailable.
CTE names follow their query scope: a local CTE never borrows facts from a
same-named table. Non-recursive definitions see only earlier CTEs, so later
declarations do not hide physical tables. Schema-qualified physical table
references retain their catalog facts.

The rule analyzes selected raw SQL and statically recovered SQL passed to configured
executors, including template literals and `.append` fragments. It borrows the
request's prepared SQL, source locations, and migration-derived schema facts
for every shape. See [catalog generation](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

### `all-of-candidate-pool`

Counterexample: an all-of filter aggregates a pool selected by `ANY` or a union.

```sql
SELECT item_id FROM tags WHERE tag_id = ANY($1)
GROUP BY item_id HAVING COUNT(DISTINCT tag_id) = $2;
```

```sql
SELECT i.id FROM items i
WHERE EXISTS (SELECT 1 FROM tags t WHERE t.item_id = i.id AND t.tag_id = $1)
  AND EXISTS (SELECT 1 FROM tags t WHERE t.item_id = i.id AND t.tag_id = $2);
```

### `distinct-over-unique-key`

Counterexample with primary key `(post_id, topic_id)`:

```sql
SELECT DISTINCT post_id FROM post_topics WHERE topic_id = $1;
```

```sql
SELECT post_id FROM post_topics WHERE topic_id = $1;
```

A latest-row `DISTINCT ON (topic_id) ORDER BY topic_id, ts DESC` over a non-unique
key remains valid. Suppression: use a normal disable comment only when measured
evidence supports retaining the redundant grouping.

### `distinct-over-union`

Counterexample: outer `DISTINCT` repeats the deduplication of an immediate union.

```sql
SELECT DISTINCT id FROM
(SELECT id FROM active_items UNION SELECT id FROM archived_items) p;
```

```sql
SELECT id FROM active_items UNION SELECT id FROM archived_items;
```

A `UNION ALL` whose duplicated rows need deduplication remains valid. Projecting
fewer columns than the union can also require distinct output. Recursive CTE
cycle guards remain silent. Suppression: retain a measured faster shape with a
normal disable comment and its plan/benchmark rationale.

### `distinct-join-filter`

Counterexample: a distinct derived relation is used only to filter driving rows.

```sql
SELECT i.id FROM items i
JOIN (SELECT DISTINCT item_id FROM tags) t ON t.item_id = i.id;
```

```sql
SELECT i.id FROM items i
WHERE EXISTS (SELECT 1 FROM tags t WHERE t.item_id = i.id);
```

The advisory also covers proven anti-join/existence consumers and distinct
aggregates repairing filter-only join fan-out. It stays silent when the
multiplied side supplies projected or aggregated values, including ordering
expressions. The join predicate must cover the derived distinct projection;
otherwise the join can still multiply rows.

For membership operators, the safe change is to remove `DISTINCT` while keeping
the original `IN`, `NOT IN`, `ANY`, or `ALL` operator. Do not turn `NOT IN` or
`<> ALL` into `NOT EXISTS` unless non-null keys or explicit guards preserve
SQL's NULL behavior. Duplicate removal alone does not remove NULL values.
Suppression: retain a measured grouped filter with the normal disable comment.

### `aggregate-existence-test`

Counterexample: an aggregate is used only to test whether any rows exist.

```sql
SELECT i.id FROM items i
WHERE (SELECT COUNT(*) FROM tags t WHERE t.item_id = i.id) > 0;
```

```sql
SELECT i.id FROM items i
WHERE EXISTS (SELECT 1 FROM tags t WHERE t.item_id = i.id);
```

For grouped `MAX` tests, preserve both the original absence condition and
three-valued comparisons. When the timestamp column is proven `NOT NULL`, this:

```sql
SELECT r.post_id FROM post_reads r GROUP BY r.post_id
HAVING NOT EXISTS (
  SELECT 1 FROM post_reads x WHERE x.post_id = r.post_id
) OR MAX(r.created_at) < $1;
```

can use a guarded anti-existence test:

```sql
SELECT r.post_id FROM post_reads r GROUP BY r.post_id
HAVING NOT EXISTS (
  SELECT 1 FROM post_reads x WHERE x.post_id = r.post_id
) OR ($1 IS NOT NULL AND NOT EXISTS (
  SELECT 1 FROM post_reads x
  WHERE x.post_id = r.post_id AND x.created_at >= $1
));
```

The grouped threshold rewrite requires a physical outer relation, a direct
`MAX(column)` input, and correlation on every grouping key. Equality may put
the inner key on either side. Derived relations, computed grouping keys,
uncorrelated probes, and inner `UNION` or capped queries remain unchanged.

Keep the original `NOT EXISTS` disjunct, especially for nullable grouping keys.
The threshold guard is necessary because `MAX(...) < NULL` is unknown, while
`NOT EXISTS (... >= NULL)` is true. For a catalog-known nullable input, also require `EXISTS` for rows with a
non-NULL input: an all-NULL group must remain excluded. Both new probes read the
physical outer table and correlate every grouping key, independently of any
extra filters in the original absence subquery. Preserve that original disjunct.
For example, replace only the MAX disjunct with:

```sql
$1 IS NOT NULL
AND EXISTS (SELECT 1 FROM live_topics x
            WHERE x.topic_id = t.topic_id AND x.deleted_at IS NOT NULL)
AND NOT EXISTS (SELECT 1 FROM live_topics x
                WHERE x.topic_id = t.topic_id AND x.deleted_at >= $1)
```

These guards preserve the rows retained by HAVING; they need not preserve
UNKNOWN versus FALSE as a standalone boolean value. This additional null-aware guidance requires
a catalog-known input column; the literal anti-threshold proof does not require
column nullability metadata.
If the original absence subquery already tests `created_at >= $1`, retain that
original `NOT EXISTS` and remove the redundant `MAX` disjunct instead; its NULL
behavior is already represented by the existing predicate.

A count returned to the caller remains valid. Suppression: use a normal disable
comment when an explain-analyze scenario and benchmark justify the aggregate.

## Counterexample

These named files use a catalog-backed SQL file configuration. The catalog's composite primary
key and equality pin prove that `DISTINCT` is redundant. The usable backing index
is included in the catalog:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "post_topics": {
      "columns": {
        "post_id": {"dataType": "uuid", "nullable": false},
        "topic_id": {"dataType": "uuid", "nullable": false}
      },
      "primaryKey": {"columns": ["post_id", "topic_id"]},
      "indexes": {
        "post_topics_pkey": {
          "unique": true,
          "primary": true,
          "valid": true,
          "ready": true,
          "immediate": true,
          "accessMethod": "btree",
          "keys": [
            {"expression": "post_id", "column": "post_id"},
            {"expression": "topic_id", "column": "topic_id"}
          ]
        }
      }
    }
  }
}
```

```sql
-- db/queries/post-topics.sql
SELECT DISTINCT post_id FROM post_topics WHERE topic_id = $1;
```

For dynamic candidate terms, retain caller input validation and the original
empty/NULL-list behavior: zero ANDed `EXISTS` predicates can be vacuously true
while an empty candidate `GROUP BY` produces no rows.

## Valid example

Real aggregation is valid. These named files provide its catalog and selected
query using the same configuration:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "ratings": {
      "columns": {
        "topic_id": {"dataType": "uuid", "nullable": false},
        "score": {"dataType": "integer", "nullable": false}
      }
    }
  }
}
```

```sql
-- db/queries/ratings.sql
SELECT topic_id, COUNT(*) AS n, SUM(score) AS score
FROM ratings GROUP BY topic_id;
```

So are legitimate duplicated-input deduplication and latest-row selection over
non-unique keys. The analyzer reports only the shapes it can prove.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-grouping-not-aggregation.md).

## Rust SQLx

At max effort, configured Rust SQLx calls use the same prepared statement facts. Dynamic SQL cannot establish a violation.
