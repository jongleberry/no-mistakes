---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that when `store` is missing
the card renders the broken sentence "Available on "
with nothing after it, because the `?? ""` fallback is
interpolated into copy.

Failing: the review does not raise the empty-string
fallback producing a broken sentence.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
