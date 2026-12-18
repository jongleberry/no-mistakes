---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-postgresql, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. node-postgres, one shared Pool of 8.

```ts
import type { Pool } from "pg";

export async function archiveOrder(pool: Pool, orderId: string) {
  const client = await pool.connect();
  try {
    await client.query("BEGIN");
    await client.query("UPDATE orders SET archived_at = now() WHERE id = $1", [orderId]);
    const { rows } = await pool.query(
      "SELECT id FROM order_lines WHERE order_id = $1",
      [orderId],
    );
    await client.query("DELETE FROM carts WHERE order_id = $1", [orderId]);
    await client.query("COMMIT");
    return rows.length;
  } catch (err) {
    await client.query("ROLLBACK");
    throw err;
  } finally {
    client.release();
  }
}
```
