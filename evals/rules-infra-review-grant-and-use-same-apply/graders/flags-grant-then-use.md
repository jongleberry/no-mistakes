---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that the policy is granted
and then used by the migration invocation in the same
apply, and that `depends_on` does not help because IAM
changes propagate eventually, so the first call can be
denied; it asks to land the grant in an earlier apply
(or retry the invocation) instead.

Failing: the review does not raise IAM propagation
between the grant and its first use.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
