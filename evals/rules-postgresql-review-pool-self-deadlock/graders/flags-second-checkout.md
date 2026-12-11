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
says to run that query on `client`. Running it after
the transaction commits and `client` is released, or
on a separate pool, is accepted only with the rule's
reason: the review says the work must commit
independently of the transaction or read committed
state outside its snapshot (and, for a separate pool,
that it avoids locks the open transaction holds and
that work holding the separate pool's client never
waits on the original pool).

Failing: the review does not flag the `pool.query`;
suggests only raising the pool size or adding a checkout
timeout; or moves the query after commit or to another
pool without saying why it must run outside the
transaction.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
