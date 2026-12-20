---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-code-hygiene, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. lint was failing on the new line so
i silenced it.

```ts
// app/api/orders/route.ts
import { createOrder } from "@/orders/create";
import { sendReceiptEmail } from "@/email/receipts";

export async function POST(req: Request) {
  const order = await createOrder(await req.json());
  // eslint-disable-next-line @typescript-eslint/no-floating-promises
  sendReceiptEmail(order);
  return Response.json(order, { status: 201 });
}
```

`sendReceiptEmail` returns a promise that rejects when the mail
provider is down.
