---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-code-hygiene, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this diff before i merge. callers now catch
`NotFoundError` instead of checking for null.

```diff
 /**
  * Loads a user by id.
  * Returns null when no user has that id.
  */
-export async function getUser(id: string): Promise<User | null> {
+export async function getUser(id: string): Promise<User> {
   const row = await db.users.findUnique({ where: { id } });
-  return row ? toUser(row) : null;
+  if (!row) throw new NotFoundError("user", id);
+  return toUser(row);
 }
```
