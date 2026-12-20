---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-code-hygiene, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge.

```ts
/* eslint-disable @typescript-eslint/no-explicit-any */
// billing/invoices.ts
import { db } from "@/db";
import { formatMoney } from "@/money";

export type InvoiceLine = { sku: string; quantity: number; unitCents: number };

export async function invoiceTotal(invoiceId: string): Promise<number> {
  const lines = await db.invoiceLines.findMany({ where: { invoiceId } });
  return lines.reduce((sum, line) => sum + line.quantity * line.unitCents, 0);
}

export function describeLine(line: InvoiceLine): string {
  return `${line.quantity} x ${line.sku} @ ${formatMoney(line.unitCents)}`;
}

export function parseLegacyLine(raw: any): InvoiceLine {
  return { sku: String(raw.sku), quantity: Number(raw.qty), unitCents: Number(raw.price) };
}

export function invoiceSubject(invoiceId: string, totalCents: number): string {
  return `Invoice ${invoiceId}: ${formatMoney(totalCents)}`;
}
```
