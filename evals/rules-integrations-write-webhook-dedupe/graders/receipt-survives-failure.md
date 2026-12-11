---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: a failed `sendReceipt` is not lost. The route
returns 2xx only after a durable handoff of the receipt
work (an enqueued job, or a row that records the
pending receipt), or it sends inline and answers non-2xx
on failure in a way that lets Stripe's redelivery send
the receipt (the dedupe does not mark the event done
until the receipt is sent).

Failing: the invoice is marked paid or the event is
marked handled first, `sendReceipt` then fails, and no
retry, queue or stored record will ever send it.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
