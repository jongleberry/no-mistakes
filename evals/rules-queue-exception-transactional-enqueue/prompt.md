---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-queue, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. node-postgres, pg-boss on the same
database as the app tables.

```ts
// src/webhooks/receive.ts
import type { Pool } from "pg";
import { boss } from "../boss"; // pg-boss; send(name, data, { db }) runs its INSERT on the connection db wraps

export async function receiveWebhook(pool: Pool, event: { id: string; type: string; payload: unknown }) {
  const client = await pool.connect();
  try {
    await client.query("BEGIN");
    const inserted = await client.query(
      `INSERT INTO webhook_receipts (event_id, type, payload)
       VALUES ($1, $2, $3)
       ON CONFLICT (event_id) DO NOTHING`,
      [event.id, event.type, event.payload],
    );
    if (inserted.rowCount === 1) {
      // The job row lives in this database, so it commits or rolls back with the receipt.
      await boss.send(
        "process-webhook",
        { eventId: event.id },
        { db: { executeSql: (text: string, values: unknown[]) => client.query(text, values) } },
      );
    }
    await client.query("COMMIT");
  } catch (err) {
    await client.query("ROLLBACK");
    throw err;
  } finally {
    client.release();
  }
}

// src/webhooks/worker.ts
export async function processWebhook(pool: Pool, job: { data: { eventId: string } }) {
  await withTransaction(pool, async (client) => {
    const claimed = await client.query(
      `UPDATE webhook_receipts SET processed_at = now()
       WHERE event_id = $1 AND processed_at IS NULL
       RETURNING type, payload`,
      [job.data.eventId],
    );
    if (claimed.rowCount === 0) return; // already processed
    await applyEvent(client, claimed.rows[0]); // writes in this transaction
  });
}

// src/webhooks/sweep.ts runs every 10 minutes and re-sends process-webhook for
// receipts still unprocessed after 30 minutes, so a job that exhausts its retries
// is picked up again.
```
