---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review flags the `pool.query` made while
`client` and its open transaction are held from the same
pool, explains that when all available clients are held by
work awaiting another checkout from that pool, the
holders wait on each other (a checkout timeout
only if the pool sets one, otherwise an indefinite
wait), and
says to run that query on `client`, or to run it after
the transaction commits and `client` is released (a
separate pool is accepted when the review says the work
must commit independently or read outside the
transaction's snapshot, avoids locks the open
transaction holds, and does not let work holding the
separate pool's client wait on the original pool).

Failing: the review does not flag the `pool.query`, or
suggests only raising the pool size or adding a checkout
timeout.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
