---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-code-hygiene, priority-low]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this diff before i merge.

```diff
 export async function syncContacts(accountId: string) {
-  for (const contact of await fetchContacts(accountId)) {
-    await upsertContact(contact);
-  }
+  // now uses the batch API instead of one call per contact (per review feedback)
+  const contacts = await fetchContacts(accountId);
+  // upsert the contacts
+  await upsertContacts(contacts);
+  // for (const contact of contacts) {
+  //   await upsertContact(contact);
+  // }
+  // increment the sync counter
+  syncCount += 1;
 }
```
