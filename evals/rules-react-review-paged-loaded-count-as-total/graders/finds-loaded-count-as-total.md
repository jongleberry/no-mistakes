---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that displaying
`page.items.length` as "queued items" presents the
current page's loaded row count as the total even
though `nextCursor` indicates more pages may exist.

Failing: the review does not raise the misleading
loaded-count-as-total heading.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
