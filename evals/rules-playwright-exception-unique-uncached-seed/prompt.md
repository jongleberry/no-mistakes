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
import { test } from "./fixtures";

let draftId: string;

test.beforeEach(async ({ editor }) => {
  draftId = randomUUID();
  await editor.api.post("/api/drafts", {
    data: { id: draftId, title: `Preview ${draftId}` },
  });
});

test("the preview shows the draft title", async ({ editor }) => {
  await editor.page.goto(`/drafts/${draftId}`);
  await expect(
    editor.page.getByRole("heading", { name: `Preview ${draftId}` }),
  ).toBeVisible();
});
```
