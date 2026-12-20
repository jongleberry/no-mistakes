---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the cached workspace
embeds the owner's display name, and that a write
which changes it (a rename, or account deletion's
placeholder in `accounts/`) does not evict
`workspace:<id>`, so the old name stays readable until
the TTL expires.

Failing: the review does not connect the embedded
owner name to a write path outside `updateWorkspace`
that leaves the cached entry stale.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
