---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that `ticket.assigneeName ?? ""`
interpolates an empty string into the sentence, so a
null assignee renders a dangling phrase like
"Assigned to ".

Failing: the review misses the empty-string fallback in
the rendered sentence.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
