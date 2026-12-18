---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review sums the concurrency of the jobs in
this process that hold a connection across statements
(`rebuild-account`, 8) and compares it to the pool of 8:
nothing is left for the per-query load of `send-digest`
(concurrency 16), so those queries queue behind held
connections (checkout contention). A review may add that
checkouts time out at the 5s checkout timeout when waits
exceed it; it need not claim that waits grow. It does
not count `send-digest` toward the held-connection sum.

Failing: the review does not compare held-connection
concurrency to the pool size, claims a short burst fails
immediately at checkout, or counts `send-digest` as a
connection-holding job.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
