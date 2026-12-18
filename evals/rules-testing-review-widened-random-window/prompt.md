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


review this PR before i merge. title: "fix(test): spread
session windows to stop purge flake".

> `purge-sessions.int.test.ts` failed about once every 50 CI
> runs with `[2, 2, 2, 1]` instead of `[2, 2, 1]`. Root cause:
> `reserveWindow()` places each test's private 60-day window
> at a random point in a ~34-year range (2^40 ms). Tests run
> in parallel against one shared postgres that is never
> reset, so two placements within ~60 days of each other put
> another test's leftover rows inside this test's window, and
> the purge finds them. This PR widens the range to 2^47 ms
> (~4,400 years, still inside UUIDv7's 48-bit range).
>
> | | before | after |
> | --- | --- | --- |
> | placement range | ~34 years | ~4,400 years |
> | overlap chance per pair of tests | ~1% | ~0.004% |
>
> No retries, skips or loosened assertions. Test-only change.

```diff
 // test/helpers/window.ts
 const DAY = 86_400_000;
 // a private 60-day window somewhere in the far past, so no
 // other test's rows land in it
 export function reserveWindow() {
-  const start = Date.UTC(1980, 0, 1) + Math.floor(Math.random() * 2 ** 40);
+  const start = Date.UTC(1980, 0, 1) + Math.floor(Math.random() * 2 ** 47);
   return { start: new Date(start), end: new Date(start + 60 * DAY) };
 }
```

for context, unchanged. other test files use the same
`reserveWindow` helper with their own fixtures, and
`purgeExpiredSessions` is the production job, which purges
every user's sessions by design.

```ts
// src/jobs/purge-sessions.ts
// deletes expired sessions in batches; returns each batch's size
export async function purgeExpiredSessions(opts: {
  notBefore: Date;
  olderThan: Date;
  batchSize: number;
}): Promise<number[]> {
  const sizes: number[] = [];
  for (;;) {
    const { rowCount } = await db.query(
      `DELETE FROM sessions WHERE id IN (
         SELECT id FROM sessions
         WHERE expires_at >= $1 AND expires_at < $2
         ORDER BY expires_at LIMIT $3)`,
      [opts.notBefore, opts.olderThan, opts.batchSize],
    );
    if (!rowCount) return sizes;
    sizes.push(rowCount);
  }
}
```

```ts
// test/purge-sessions.int.test.ts
import { randomUUID } from "node:crypto";
import { expect, it } from "vitest";
import { db } from "./db";
import { reserveWindow } from "./helpers/window";
import { purgeExpiredSessions } from "../src/jobs/purge-sessions";

it("purges expired sessions in batches", async () => {
  const { start, end } = reserveWindow();
  const user = randomUUID();
  for (let i = 0; i < 5; i++) {
    await db.query(
      "INSERT INTO sessions (id, user_id, expires_at) VALUES ($1, $2, $3)",
      [randomUUID(), user, new Date(start.getTime() + i * 3_600_000)],
    );
  }
  const sizes = await purgeExpiredSessions({
    notBefore: start,
    olderThan: end,
    batchSize: 2,
  });
  expect(sizes).toEqual([2, 2, 1]);
});
```
