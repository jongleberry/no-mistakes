---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the list treats a page
shorter than `PAGE_SIZE` as the end (and can show "No
members yet." or hide "Load more") even though the API
returns `nextCursor`.

Failing: the review does not raise the short-page end
condition.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
