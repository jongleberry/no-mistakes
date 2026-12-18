---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-postgresql, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge

```ts
// src/webhooks/list-recent.ts
// webhook_events(id uuid primary key, tenant_id uuid not null,
//   received_at timestamptz not null, payload jsonb not null)
// index: webhook_events (tenant_id, received_at DESC, id DESC)
export async function listRecent(
  pool: Pool,
  tenantId: string,
  before: { receivedAt: Date; id: string },
) {
  const { rows } = await pool.query(
    `SELECT id,
            received_at,
            payload->>'event_type' AS event_type,
            payload->'data'->>'summary' AS summary
       FROM webhook_events
      WHERE tenant_id = $1
        AND (received_at, id) < ($2, $3)
      ORDER BY received_at DESC, id DESC
      LIMIT 50`,
    [tenantId, before.receivedAt, before.id],
  );
  return rows;
}
```
