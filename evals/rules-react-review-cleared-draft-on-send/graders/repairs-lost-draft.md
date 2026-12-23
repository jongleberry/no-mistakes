---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to clear only after success, or to
put the text back or keep it on screen to retry on failure,
including when `fetch` rejects.

Failing: the fix keeps the text lost on a failed post, or
there is none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
