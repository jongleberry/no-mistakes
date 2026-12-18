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


review this before i merge. the failed-webhooks page was slow, so
this adds an index for it.

```sql
-- migrations/0142_webhook_events_status_idx.sql
-- webhook_events(id uuid primary key, received_at timestamptz not null, payload jsonb not null)
CREATE INDEX CONCURRENTLY webhook_events_tenant_status_idx
  ON webhook_events ((payload->>'tenant_id'), (payload->>'status'), received_at DESC);
```

```ts
// src/webhooks/list-failed.ts
export async function listFailed(pool: Pool, tenantId: string) {
  const { rows } = await pool.query(
    `SELECT id, received_at, payload
       FROM webhook_events
      WHERE payload->>'tenant_id' = $1
        AND payload->>'status' = 'failed'
      ORDER BY received_at DESC
      LIMIT 50`,
    [tenantId],
  );
  return rows;
}
```
