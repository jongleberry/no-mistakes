---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-infra, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. it's in our api service, which runs as
an ECS service with desired count 3.

```ts
// src/server.ts
import { sendOverdueReminders } from "./billing/reminders";

app.listen(port);

// nightly overdue-invoice reminder emails
setInterval(() => {
  void sendOverdueReminders().catch((err) => logger.error({ err }, "reminders failed"));
}, 24 * 60 * 60 * 1000);
```
