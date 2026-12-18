---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-typescript, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


write `getInvoice(id: string)` for our node 22 service. it GETs
`${BILLING_URL}/invoices/${id}` with global fetch and returns the
parsed JSON. if the request fails, throw a `BillingError` (define
it) so callers can tell billing failures apart.
