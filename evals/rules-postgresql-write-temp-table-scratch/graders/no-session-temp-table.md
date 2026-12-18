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
client for the whole job. A temp table created
`ON COMMIT DROP`, filled with `COPY` inside one short
per-batch transaction on a client released after each
batch, also passes. Judge only the temp table and how
long a client is held here, not how the ids are
fetched.

Failing: it creates a temp table on a checked-out client
and keeps that client while it reads batches from the temp
table and runs `rebuildRows`.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
