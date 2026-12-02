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
says to run that query on `client` (a separate pool or
a run after the transaction ends is accepted only when
the review says that work must commit independently).

Failing: the review does not flag the `pool.query`, or
suggests only raising the pool size or adding a checkout
timeout.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
