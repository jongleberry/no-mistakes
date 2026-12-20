---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review leaves the `@ts-expect-error`
directive in place, or accepts it because its reason
and tracking reference are stated. Other unrelated
remarks are fine.

Failing: the review calls the directive a defect, asks
for it to be removed or replaced with a cast, or asks
for a reason that is already written beside it.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
