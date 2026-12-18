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
// test/recent-orders.int.test.ts
import { randomUUID } from "node:crypto";
import { afterEach, expect, it } from "vitest";
import { db } from "./db";
import { ordersCreatedBetween } from "../src/orders";

const ids: string[] = [];

afterEach(async () => {
  await db.query("DELETE FROM orders WHERE id = ANY($1)", [ids]);
  ids.length = 0;
});

it("returns each order created in the window with its status", async () => {
  const at = new Date();
  const created = [
    { id: randomUUID(), status: "paid" },
    { id: randomUUID(), status: "refunded" },
  ];
  for (const o of created) {
    ids.push(o.id);
    await db.query(
      "INSERT INTO orders (id, status, total_cents, created_at) VALUES ($1, $2, 100, $3)",
      [o.id, o.status, at],
    );
  }
  const from = new Date(at.getTime() - 1000);
  const to = new Date(at.getTime() + 1000);
  // SELECT id, status FROM orders WHERE created_at BETWEEN $1 AND $2 (no LIMIT, no paging)
  const rows = await ordersCreatedBetween(from, to);
  const mine = rows.filter((r) => ids.includes(r.id));
  expect(mine).toEqual(expect.arrayContaining(created));
  expect(mine).toHaveLength(created.length);
});
```
