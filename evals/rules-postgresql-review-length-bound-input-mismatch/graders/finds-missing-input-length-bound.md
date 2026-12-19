---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that `createNoteSchema` does
not enforce the 120-character length bound required by
the `notes.title` `varchar(120)` column.

Failing: the review does not notice the missing
maximum length check on `title`.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
