# `postgres-indexed-predicates`

## Options and defaults

To keep the default executors (`query`, `read`, `write`) and add a pool,
use `extraExecutorNames: [readPool]`. To replace the defaults, use
`executorNames` instead. Choose only one. `excludeExecutorNames: [query]`
removes a name from the resulting selection. By default there are no
additions or exclusions.

For clients created by an imported factory, set `executorFactoryNames: [connect]`
to check calls such as `const client = connect()` followed by `client.query(...)`.
Set `executorTypeNames: [Client]` to check `tx.query(...)` on a parameter
declared as `tx: Client` with an imported type. Both lists default to empty.

Enable this rule for large tables where a full scan is a problem.

```yaml
rules:
  - rule: postgres-indexed-predicates
    scope: repository
    options:
      tables: [uploads]
      schemaCatalogPath: db/schema.json
      sqlInclude: ["queries/**/*.sql"]
      importSpecifier: db
      executorNames: [query]
      trustedSqlTags: [{module: db, name: sql}]
```

Run `no-mistakes check --root . --format json` or the async Node check API.
The required `tables` list must contain at least one table name with a non-space character. An
unmatched entry points to the configuration. For migrations instead of an external
catalog, omit `schemaCatalogPath`, set `postgresCatalog.schema` to the owning
schema and set `postgresCatalog.sqlInclude` to the migration globs. Use `include` and `exclude` to
scope application files.

## Effort

The rule uses maximum effort. It always reports unresolved lookups as
`unanalyzable`. There is no default table list. Without an explicit SQL
selection the normal PostgreSQL scope applies.

## Valid example

Only one required filter needs an index. Here the primary key covers the lookup.

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "uploads": {
      "columns": {
        "id": { "dataType": "bigint" },
        "batch_id": { "dataType": "bigint" }
      },
      "primaryKey": { "columns": ["id"] }
    }
  }
}
```

```sql
-- queries/read.sql
SELECT id FROM uploads WHERE id = $1 AND batch_id = $2;
```

## Counterexample

The primary key orders the result but does not support the filter. Adding
`CREATE INDEX ON uploads (batch_id)` covers this query. Dropping that
index brings the finding back.

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "uploads": {
      "columns": {
        "id": { "dataType": "bigint" },
        "batch_id": { "dataType": "bigint" }
      },
      "primaryKey": { "columns": ["id"] }
    }
  }
}
```

```sql
-- queries/read.sql
SELECT id FROM uploads WHERE batch_id = $1 ORDER BY id;
```

## Fix

For `WHERE batch_id = $1`, add an index leading with `batch_id` or constrain
another indexed key. A trailing column alone does not cover a lookup.
Match the indexed expression and include every AND term of a partial
index condition. Check the leading key's collation and operator class
against the query. Keep the column collation and index key metadata in
the catalog so the check can distinguish an incompatible index from an
unknown one. A local indexed lookup also counts inside a derived table
or CTE. An outer filter alone cannot prove coverage of the base table.
For a grouping key filtered in `HAVING`, check the scan condition with
`EXPLAIN`. An indexed `WHERE` condition can already cover the same lookup.
For an unanalyzable result, make the predicate static, separate a joined
lookup or supply complete schema evidence.

## Catalog expressions and limits

Use the original SQL in queries. For example, a saved catalog can print
`lower(email::text)` for `lower(email)` on a varchar column, or print
`phase IN ('paid', 'pending')` as `phase = ANY (ARRAY[...])`. The rule
compares parsed expressions using column types. A parameter in place of
a required literal leaves the partial index uncertain.

Time bounds can use `now()`, `CURRENT_TIMESTAMP`, `transaction_timestamp()`
or `statement_timestamp()` with a constant interval. A volatile clock or
an interval read from the row leaves the bound uncertain.

Two cases still need manual verification with `EXPLAIN`.

- The rule does not resolve cross-type operators for equality, ranges,
  `IN`, `ANY` or `BETWEEN`. For a bigint key, `id = $1::numeric` or
  `id = 1.5` can appear covered even when PostgreSQL converts the column
  to numeric. Bind values using the key's type.
- The check uses the named relation's indexes. A scan of an inheritance
  parent without `ONLY` also visits children. Check each child's indexes
  separately because a parent's index does not cover its children.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Use `no-mistakes-disable-next-line postgres-indexed-predicates` before a
reviewed exception, `no-mistakes-disable-line postgres-indexed-predicates`
on the line or `no-mistakes-disable-file postgres-indexed-predicates` at
the top of a file. Use the host language's comment syntax.
