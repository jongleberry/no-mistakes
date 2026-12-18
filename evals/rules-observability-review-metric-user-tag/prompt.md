---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-observability, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge

```ts
import { logger } from "../logger";
import { metrics } from "../metrics";

export async function onCheckoutFailed(user: { id: string; email: string }, reason: string) {
  metrics.increment("checkout.failed", { userId: user.id, reason });
  logger.warn({ email: user.email, reason }, "checkout failed");
}
```
