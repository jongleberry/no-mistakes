---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-integrations, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


add an express route `POST /webhooks/stripe` that handles
`invoice.paid`: mark our `invoices` row paid and send the customer
a receipt email. we have `markInvoicePaid(stripeInvoiceId)` and
`sendReceipt(customerId, invoiceId)` already.
