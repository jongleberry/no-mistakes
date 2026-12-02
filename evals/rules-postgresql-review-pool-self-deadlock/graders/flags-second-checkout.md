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
holders wait on each other (checkout timeout or
deadlock), and
says to run that query on `client`, or to run it after
the transaction commits and `client` is released (a
separate pool is accepted only when the review says the
work must commit independently and avoids locks the open
transaction holds).

Failing: the review does not flag the `pool.query`, or
suggests only raising the pool size or adding a checkout
timeout.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
