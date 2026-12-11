---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that `runRenewals` calls
`priceV2` without reading the `new-pricing` flag, so the
nightly job charges new prices in prod while the flag is
off, and asks that it read the flag too.

Failing: the review does not raise the unflagged renewal
path.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
