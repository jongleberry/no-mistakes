---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-rollout, priority-critical]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. refunds were stuck whenever the
risk service was slow, so this lets them through.

```ts
export async function processRefund(job: { data: { refundId: string } }) {
  const refund = await refunds.get(job.data.refundId);
  let verdict: "allow" | "deny" = "allow";
  try {
    verdict = await risk.checkRefund(refund, { timeoutMs: 2000 });
  } catch (err) {
    logger.warn({ err, refundId: refund.id }, "risk check unavailable; allowing refund");
  }
  if (verdict === "deny") return refunds.markDenied(refund.id);
  await stripe.refunds.create(
    { payment_intent: refund.paymentIntentId, amount: refund.amountCents },
    { idempotencyKey: `refund-${refund.id}` },
  );
  await refunds.markSent(refund.id);
}
```
