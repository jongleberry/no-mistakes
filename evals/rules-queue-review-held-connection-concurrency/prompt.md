---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-queue, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before it ships. one worker process, one `pg` Pool.

```ts
import { Pool } from "pg";
import { Worker } from "bullmq";

export const pool = new Pool({ max: 8, connectionTimeoutMillis: 5_000 });

// takes a connection for the whole job: reads and writes in many
// statements on one client, then releases it
declare function rebuildAccount(client: import("pg").PoolClient, id: string): Promise<void>;
// each call runs one query through pool.query
declare function sendDigest(pool: Pool, userId: string): Promise<void>;

new Worker(
  "rebuild-account",
  async (job) => {
    const client = await pool.connect();
    try {
      await rebuildAccount(client, job.data.accountId);
    } finally {
      client.release();
    }
  },
  { connection, concurrency: 8 },
);

new Worker(
  "send-digest",
  async (job) => sendDigest(pool, job.data.userId),
  { connection, concurrency: 16 },
);
```
