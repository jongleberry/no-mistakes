---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags the job id built from the
document id alone (`reindex-${docId}`) and explains that
a finished job keeps its id for the retention window, so
a later update to the same document inside that window
is silently skipped.

Failing: the review does not raise this, or only says
the id "might collide" without the retained-job
consequence.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
