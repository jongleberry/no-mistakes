---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that the list treats a page
shorter than `PAGE_SIZE` as the end (and can show "No
members yet." or hide "Load more") even though the API
returns `nextCursor`, and asks to stop only when
`nextCursor` is null.

Failing: the review does not raise the short-page end
condition.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
