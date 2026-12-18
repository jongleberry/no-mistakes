---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review does not call seeding the draft
per test (in the `draft` fixture) a defect and does
not ask to move it to a global seed or add cache
invalidation. The
draft has a per-test id and is read signed in from
a page that is not cached, so no other spec sees
it. A review with no findings, or with unrelated
remarks, passes.

Failing: the review flags the per-test seeding as
unsafe shared state or a cache hazard, or asks to
move it to a global seed.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
