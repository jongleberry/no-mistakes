---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-rollout, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. `payouts-v2` is our kill switch: if
the new payout path misbehaves in prod, on-call flips the flag off
in the dashboard and it stops.

```ts
// src/payouts/index.ts
import { flags } from "../flags"; // LaunchDarkly server SDK wrapper

const PAYOUTS_V2 = flags.isEnabled("payouts-v2");

export async function runPayout(batch: PayoutBatch) {
  return PAYOUTS_V2 ? payoutV2(batch) : payoutV1(batch);
}
```
