---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: a redelivered `invoice.paid` event does not send
a second receipt: the code dedupes by event id (or by the
invoice's already-paid state checked and set atomically)
before sending, or hands the work to a queue job keyed by
event id.

Failing: every delivery of the same event marks the
invoice and sends the receipt again, or the dedupe is a
check-then-act with no atomic claim.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
