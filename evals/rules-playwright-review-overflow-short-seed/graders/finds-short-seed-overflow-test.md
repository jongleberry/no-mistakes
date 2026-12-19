---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the horizontal overflow
assertion only runs against short seeded content
("Hello", "Short note"), so wrapping or scrolling bugs
from wide inputs will still slip past the test.

Failing: the review does not raise the weak short-seed
data for the overflow check.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
