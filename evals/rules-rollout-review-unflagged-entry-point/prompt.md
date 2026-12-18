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


review this before i merge. the new pricing must stay off in prod
until finance signs off.

```ts
// src/pricing/flags.ts
export const newPricing = () => flags.isEnabled("new-pricing");

// src/api/routes/quote.ts
router.post("/quote", async (req, res) => {
  const price = newPricing() ? priceV2(req.body) : priceV1(req.body);
  res.json({ price });
});

// src/jobs/renewals.ts  (nightly, bills every subscription due today)
export async function runRenewals() {
  for (const sub of await dueSubscriptions()) {
    await chargeSubscription(sub, priceV2(sub.plan));
  }
}
```
