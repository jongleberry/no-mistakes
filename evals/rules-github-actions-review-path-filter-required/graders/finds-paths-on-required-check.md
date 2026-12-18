---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags the `paths:` filter on the
`pull_request` trigger as a problem for a required
check: a PR touching no listed path never runs the
workflow, so the required "backend / test" check is
never reported and the PR cannot merge.

Failing: the review does not raise this.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
