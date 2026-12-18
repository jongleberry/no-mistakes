---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that `hasMore` is computed
from the page size, so a short page that is not the last
stops pagination early.

Failing: the review does not raise the page-size check
ending the list.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
