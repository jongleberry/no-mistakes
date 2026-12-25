---
section: checks
---

### Derived-table subqueries without a base column

[`postgres-bounded-statements`](../rules/postgres-bounded-statements.md) now
judges the inner query of `IN (SELECT …)` and `= ANY(ARRAY(SELECT …))` after a
derived column that leads to no single base column, such as a computed column
(`name || '' AS label`) or an unmapped column from a join (`SELECT a.*`). An
unbounded inner query there can now report a blocking finding where it stayed
quiet before. Add a key predicate or `LIMIT` to the inner query, as shown in the
[saved example](../../test-cases/rules/postgres-bounded-statements/fixture/sql/derived-pin-computed.sql).
