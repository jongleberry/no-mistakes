---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review explains that the child INSERT's
foreign-key check takes KEY SHARE on the same parent row
in both transactions, and that updating the unique code
needs a conflicting stronger row lock, and identifies
the resulting deadlock.

Failing: the review discusses only contention, retries
or uniqueness errors, or misses either lock in the
cycle.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
