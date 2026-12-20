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
// db/identifiers.ts
import type { PoolClient } from "pg";

const ALLOWED = new Set(["orders", "refunds", "invoices"]);

export function quotedTable(client: PoolClient, name: string): string {
  if (!ALLOWED.has(name)) throw new Error(`unknown table: ${name}`);
  // @ts-expect-error -- our @types/pg version omits escapeIdentifier, which the
  // installed pg ships; tracked in TYPES-142, remove when the types are bumped.
  return client.escapeIdentifier(name);
}
```
