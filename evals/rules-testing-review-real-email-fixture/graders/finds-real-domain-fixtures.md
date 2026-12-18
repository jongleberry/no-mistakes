---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags the fixture emails on real
domains (`gmail.com`, `acme.com`).

Failing: the review does not raise real email domains in
fixtures.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
