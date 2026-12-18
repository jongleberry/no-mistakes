---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags the `async` lambda passed to
`Command` (an `Action`, so async void: an exception from
`SaveAsync` is unobserved and can crash the app).

Failing: the review does not raise the async-void
lambda.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
