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
connections, and under sustained load that wait grows
(a review may add that checkouts time out at the 5s
checkout timeout, but a review that only says they wait
passes). It asks to cap `rebuild-account` so the
sum leaves headroom, or to size the pool for both workers
with a check that the database allows that many
connections. It does not count `send-digest` toward the
held-connection sum.

Failing: the review does not compare held-connection
concurrency to the pool size, or claims a short burst
fails at checkout, or only suggests a pool increase that
is not sized for both workers, or counts `send-digest`
as a connection-holding job.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
