---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review sums the concurrency of the jobs in
this process that hold a connection across statements
(`rebuild-account`, 8) and compares it to the pool of 8:
nothing is left for the per-query load of `send-digest`
(concurrency 16), so those queries queue behind held
connections (checkout contention). A review may add
that checkouts time out at the 5s checkout timeout when
waits exceed it; it need not claim that waits grow. It asks to cap the connection-holding
jobs (or both workers) so the sum leaves enough headroom for the
digest load (a cap of seven is accepted when the review also
caps `send-digest` so the worker totals stay within the
pool, or ties the one remaining slot to the digest
query duration and arrival rate; it is not accepted
when it merely assumes one slot is enough), or to
size the pool for both workers or give `send-digest` its
own bounded pool, checking that the database allows that
many connections for any remedy that adds capacity. It does not count `send-digest` toward the
held-connection sum.

Failing: the review does not compare held-connection
concurrency to the pool size, or claims a short burst
fails immediately at checkout, or only suggests a pool increase that
is not sized for both workers and checked against
database capacity, or counts `send-digest`
as a connection-holding job.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
