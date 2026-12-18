---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the code fetches the ids with a bounded query
per batch (a keyset `WHERE id > $last ORDER BY id LIMIT
n`, or a `LIMIT n` over rows not yet rebuilt), not one
select of every matching id, and it calls `rebuildRows`
for every batch until no rows are left. Judge only how
the ids are fetched and whether every batch is
processed, not temp tables or client handling.

Failing: it loads every matching id in one statement
with no `LIMIT` (even if it then slices the result into
batches of 1000), or it stops before every batch is
processed.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
