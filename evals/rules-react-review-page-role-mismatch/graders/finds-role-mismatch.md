---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the page admits the
`finance` role while the API it reads allows only
`owner`, so a finance user reaches a page whose data
request is refused with 403.

Failing: the review does not raise the mismatch
between the page's roles and the API's roles.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
