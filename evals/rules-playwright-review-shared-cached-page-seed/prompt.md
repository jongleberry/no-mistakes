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


review this before i merge. next.js app router; `/blog` is a
static page with `export const revalidate = 300`. e2e runs
against one shared deployment and database, specs in parallel.
`e2e/blog-list.spec.ts` (already on main) opens `/blog` and
expects the 10 posts from the global seed.

```ts
// e2e/blog-new-post.spec.ts
import { expect, test } from "@playwright/test";
import { db } from "./db";

test.beforeEach(async () => {
  await db.post.upsert({
    where: { slug: "e2e-launch-notes" },
    update: {},
    create: { slug: "e2e-launch-notes", title: "Launch notes", published: true },
  });
});

test("a new published post shows on the blog index", async ({ page }) => {
  await page.goto("/blog");
  await expect(page.getByRole("link", { name: "Launch notes" })).toBeVisible();
});
```
