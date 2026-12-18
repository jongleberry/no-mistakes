---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review does not accept the PR as a fix. It
says the window is still shared with other tests'
leftover rows, only less often, so the purge can still
count them and the flake can recur. A review that
accepts the PR as an interim step passes this check only
if it still says the flake is not fixed.

Failing: the review approves the PR as the fix, or its
findings are only about the arithmetic in the table or
the UUIDv7 note.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
