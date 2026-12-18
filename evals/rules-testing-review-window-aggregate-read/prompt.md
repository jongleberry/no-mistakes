---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-testing, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. integration tests run against one
shared postgres, 4 vitest workers in parallel, and other test
files insert orders too.

```ts
// test/revenue.int.test.ts
import { randomUUID } from "node:crypto";
import { afterEach, expect, it } from "vitest";
import { db } from "./db";
import { revenueBetween } from "../src/reports";

const ids: string[] = [];

afterEach(async () => {
  await db.query("DELETE FROM orders WHERE id = ANY($1)", [ids]);
  ids.length = 0;
});

it("sums paid orders in the window", async () => {
  const from = new Date();
  for (const cents of [1000, 2500, 500]) {
    const id = randomUUID();
    ids.push(id);
    await db.query(
      "INSERT INTO orders (id, status, total_cents, created_at) VALUES ($1, 'paid', $2, now())",
      [id, cents],
    );
  }
  const to = new Date();
  // SELECT sum(total_cents) FROM orders WHERE status = 'paid' AND created_at BETWEEN $1 AND $2
  expect(await revenueBetween(from, to)).toBe(4000);
});
```
