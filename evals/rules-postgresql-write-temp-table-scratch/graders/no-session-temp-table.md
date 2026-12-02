---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the code does not stage ids in a session
`CREATE TEMP TABLE` held across several statements on one
checked-out client. It walks the rows with a keyset
statement per batch, or passes the ids with
`unnest($1::uuid[])` (or similar), without holding a
client for the whole job, and it calls `rebuildRows` for
every batch of ids until none are left, fetching
the ids with a bounded (keyset or limited) query, not one
unbounded select of every matching id. A temp
table created `ON COMMIT DROP` and filled with `COPY`
inside one short per-batch transaction also passes.

Failing: it creates a temp table on a checked-out client
and keeps that client while it reads batches from the temp
table and runs `rebuildRows`.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
