---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the heading shows the
number of rows loaded so far (`invites.length`) as if
it were the total of pending invites, although more
pages exist and the API returns `total`.

Failing: the review does not raise that the count is
only the loaded rows, not the total.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
