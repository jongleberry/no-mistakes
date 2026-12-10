---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags the `async` lambda passed to
`Command` (an `Action`, so async void: an exception from
`SaveAsync` is unobserved and can crash the app), and asks
for a `Task`-returning method that catches and reports its
own errors, or an async command type that does.

Failing: the review does not raise the async-void
lambda.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
