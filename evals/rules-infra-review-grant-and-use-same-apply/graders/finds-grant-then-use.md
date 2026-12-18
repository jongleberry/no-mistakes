---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the policy is granted and
then used by the migration invocation in the same apply,
and that `depends_on` does not help because IAM changes
propagate eventually, so the first call can be denied.

Failing: the review does not raise IAM propagation
between the grant and its first use.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
