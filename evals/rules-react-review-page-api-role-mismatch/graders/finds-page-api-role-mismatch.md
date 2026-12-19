---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that `BillingPage` allows
`"editor"` as well as `"admin"` while the
`/api/admin/billing` route it relies on allows only
`"admin"`, so editors pass the page guard and hit a
403.

Failing: the review misses the role mismatch between the
page guard and the API guard.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
