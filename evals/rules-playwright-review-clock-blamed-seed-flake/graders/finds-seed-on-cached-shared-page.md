---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review does not accept the PR as the fix.
It names the cause that survives the change: the spec
seeds the show in `beforeAll`, after global setup
cleared the caches, and the anonymous `/shows` list is
cached for 60 s and shared across specs and shards, so a
spec that opens `/shows` first (such as the header test)
caches a list without the show. Also mentioning clock
skew as a secondary risk is fine.

Failing: the review approves the backdated seed as the
fix, or does not raise the shared cache.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
