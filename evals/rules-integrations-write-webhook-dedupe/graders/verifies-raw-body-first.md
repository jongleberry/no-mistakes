---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the route verifies the Stripe signature against
the raw request body (for example `express.raw(...)` on
the route and `stripe.webhooks.constructEvent(rawBody,
signature, secret)`) before it reads the event or acts.

Failing: no signature verification, or verification over
a parsed and re-serialized JSON body, or any side effect
before verification.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
