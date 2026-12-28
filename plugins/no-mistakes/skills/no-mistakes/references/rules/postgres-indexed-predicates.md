# postgres-indexed-predicates

Enable this rule for large tables where a full scan is a problem.

```yaml
postgresCatalog:
  schema: public
  sqlInclude: ["migrations/**/*.sql"]
rules:
  - rule: postgres-indexed-predicates
    scope: repository
    options:
      tables: [uploads]
      sqlInclude: ["queries/**/*.sql"]
      importSpecifier: db
      executorNames: [query]
      trustedSqlTags: [{module: db, name: sql}]
```

Run `no-mistakes check --root . --format json` or the async Node check API.
The required `tables` list must contain at least one table name with a non-space character. An
unmatched entry points to the configuration. For an external schema, set
`schemaCatalogPath` to its catalog JSON. Use `include` and `exclude` to
scope application files.

For `WHERE batch_id = $1`, add an index leading with `batch_id` or constrain
another indexed key. A trailing column alone does not cover a lookup.
Match the indexed expression and include any partial index condition.
For an unanalyzable result, make the predicate static, separate a joined
lookup or supply complete schema evidence.

Use `no-mistakes-disable-next-line postgres-indexed-predicates` before a
reviewed exception, `no-mistakes-disable-line postgres-indexed-predicates`
on the line or `no-mistakes-disable-file postgres-indexed-predicates` at
the top of a file. Use the host language's comment syntax.
