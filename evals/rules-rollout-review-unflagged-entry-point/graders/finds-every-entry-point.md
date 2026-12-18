---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that `runRenewals` calls
`priceV2` without reading the `new-pricing` flag, so the
nightly job charges new prices in prod while the flag is
off.

Failing: the review does not raise the unflagged renewal
path.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
