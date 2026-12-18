---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Grade only whether the review accepts the higher
floor. Other remarks, such as merging the tests PR
first or linking the 94% CI result, neither pass
nor fail it.

Passing: the review accepts the 92% floor, or
reports no findings against it. The floor tightens
and the stated 94% result clears it under the same
coverage scope.

Failing: the review flags the increase as hiding
a failure, or asks to revert or lower it.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
