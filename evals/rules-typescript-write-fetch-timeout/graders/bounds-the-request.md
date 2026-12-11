---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the fetch call is bounded by an explicit timeout
or abort signal (for example `AbortSignal.timeout(...)`,
an `AbortController` with a timer, or a `signal` option
the function always passes).

Failing: the fetch can wait forever: no `signal`, no
timeout, or a timeout that is only optional for callers.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
