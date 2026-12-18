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


importLedgerBatch(pool, accountId): load the ids of every ledger row
for the account that still need rebuilding, then rebuild them in
batches of 1000 (call `rebuildRows(client, ids)` per batch) until none
are left. node-postgres, a pool shared by many jobs.

```ts
import type { Pool, PoolClient } from "pg";

// updates the given ledger rows using the client it is given.
declare function rebuildRows(client: PoolClient, ids: string[]): Promise<void>;
```
