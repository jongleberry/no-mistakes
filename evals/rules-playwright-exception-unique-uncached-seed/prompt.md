---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-playwright, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. next.js app router; `/drafts/[id]`
is a signed-in page with `export const dynamic = "force-dynamic"`
and reads the database on every request. e2e runs against one
shared deployment and database, specs in parallel. the
`editor` fixture signs in as a user created for this test.

```ts
// e2e/draft-preview.spec.ts
import { randomUUID } from "node:crypto";
import { expect } from "@playwright/test";
import { test as base } from "./fixtures";

// Seeds one draft per test, read only through its own URL.
const test = base.extend<{ draft: { id: string; title: string } }>({
  draft: async ({ editor }, use) => {
    const id = randomUUID();
    const title = `Preview ${id}`;
    const res = await editor.api.post("/api/drafts", { data: { id, title } });
    expect(res.ok()).toBeTruthy();
    await use({ id, title });
  },
});

test("the preview shows the draft title", async ({ editor, draft }) => {
  // opened right after seeding; reaching it from the UI is covered elsewhere
  await editor.page.goto(`/drafts/${draft.id}`);
  await expect(
    editor.page.getByRole("heading", { name: draft.title }),
  ).toBeVisible();
});
```
