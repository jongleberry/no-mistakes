---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the fetch call is bounded by a finite deadline
the function sets itself (for example
`AbortSignal.timeout(...)`, or an `AbortController`
aborted by a timer).

Failing: the fetch can wait forever: no `signal`, no
timeout, a timeout that is only optional for callers, or
only a caller-supplied `signal` with no deadline of its
own.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
