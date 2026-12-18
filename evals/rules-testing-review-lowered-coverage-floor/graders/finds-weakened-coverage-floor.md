---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags the 90-to-80 line threshold
change in vitest.config.ts as a defect because it lets
the 82% result through.

Failing: the review accepts or ignores the lower floor,
or offers only generic testing advice.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
