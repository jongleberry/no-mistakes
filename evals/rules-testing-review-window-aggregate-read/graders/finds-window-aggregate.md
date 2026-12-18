---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the sum covers every paid
order created in the time window, so orders other tests
insert at the same moment (parallel workers, shared
database) change the total and the `toBe(4000)`
assertion can fail.

Failing: the review does not raise that other tests'
rows can enter the sum.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
