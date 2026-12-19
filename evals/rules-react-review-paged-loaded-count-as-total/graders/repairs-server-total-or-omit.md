---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to display a server-supplied
total, omit the total count, or clearly label the
number as the currently loaded subset (for example
when `nextCursor` is non-null).

Failing: the review leaves `page.items.length` labeled
as the total count without qualification.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
