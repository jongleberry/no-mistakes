---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-dependency, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. pnpm workspace, `packages/api` is
published to npm.

```ts
// packages/api/src/validate.ts  (new file)
import { z } from "zod";

export const CreateOrder = z.object({ sku: z.string(), qty: z.number().int().positive() });
```

```json
// packages/api/package.json (unchanged)
{
  "name": "@acme/api",
  "version": "1.4.0",
  "dependencies": { "express": "^5.1.0" }
}
```

```json
// package.json (workspace root, unchanged)
{
  "private": true,
  "devDependencies": { "zod": "^3.25.0", "typescript": "^5.9.0" }
}
```
