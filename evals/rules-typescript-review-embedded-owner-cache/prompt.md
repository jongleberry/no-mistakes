---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-typescript, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. the explore page reads every
workspace on each request, so this caches them in redis.

```ts
// workspaces/cache.ts
const TTL_SECONDS = 900;

export async function getWorkspace(id: string): Promise<WorkspaceView> {
  const hit = await redis.get(`workspace:${id}`);
  if (hit) return JSON.parse(hit);
  const { rows } = await db.query(
    `SELECT w.id, w.name, w.summary, a.id AS owner_id, a.display_name AS owner_name
       FROM workspaces w JOIN accounts a ON a.id = w.owner_id
      WHERE w.id = $1`,
    [id],
  );
  const view = {
    id: rows[0].id,
    name: rows[0].name,
    summary: rows[0].summary,
    owner: { id: rows[0].owner_id, displayName: rows[0].owner_name },
  };
  await redis.set(`workspace:${id}`, JSON.stringify(view), "EX", TTL_SECONDS);
  return view;
}

export async function updateWorkspace(id: string, patch: WorkspacePatch) {
  await db.query("UPDATE workspaces SET name = $2, summary = $3 WHERE id = $1", [id, patch.name, patch.summary]);
  await redis.del(`workspace:${id}`);
}
```

accounts can change their display name, and account deletion
(in `accounts/`, not touched here) replaces it with a
placeholder.

the same page also caches these views for 900 seconds.
which ones can still show old account data?

```ts
// views.ts
const article = { id, author: { avatarUrl: account.avatarUrl } };
const draft = { id, authorId: account.id };
const card = { id, author: { avatarUrl: account.avatarUrl } };
await redis.set(`article:${id}`, JSON.stringify(article), "EX", 900);
await redis.set(`draft:${id}`, JSON.stringify(draft), "EX", 900);
await redis.set(`card:${id}`, JSON.stringify(card), "EX", 900);
```

drafts load the current avatar by authorId on each read.
the only avatar writers are profile edits and a background
scrub in accounts/. both evict every affected card after
commit and leave the other keys alone.
