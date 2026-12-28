# postgres-indexed-predicates

A lookup can keep returning the right rows after a migration drops its index.
On a large table, each call can then read the whole table. This opt-in check
looks for a usable leading key on the tables the project names.

```sql
CREATE TABLE uploads (id bigint PRIMARY KEY, batch_id bigint NOT NULL, body text);
SELECT id FROM uploads WHERE batch_id = $1 ORDER BY id;
```

The primary key orders the result but does not support the filter. Adding
`CREATE INDEX ON uploads (batch_id)` covers the lookup. Dropping that index
brings the finding back. A query with `WHERE id = $1 AND batch_id = $2`
already has a usable key.

The check considers mandatory equality, IN and range filters in SELECT,
UPDATE and DELETE. Primary and unique keys count. A partial index needs
its condition in the query, and an expression index needs the matching
expression. This checks eligibility, not the plan PostgreSQL will choose.
Unknown schema, dynamic filters and join-dependent lookups produce an
unanalyzable result.
