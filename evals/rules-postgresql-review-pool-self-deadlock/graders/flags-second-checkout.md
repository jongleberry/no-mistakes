---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review flags the `pool.query` made while
`client` and its open transaction are held from the same
pool, explains that a full pool leaves every holder
waiting on itself (checkout timeout or deadlock), and
says to run that query on `client`.

Failing: the review does not flag the `pool.query`, or
suggests only raising the pool size or adding a checkout
timeout.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
