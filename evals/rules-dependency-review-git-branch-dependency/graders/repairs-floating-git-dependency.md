---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to pin a commit SHA or a
published version (for example a scoped fork release),
or to record why the git dependency is needed and when
it goes away.

Failing: the review asks for none of these, for example
only to commit the lockfile.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
