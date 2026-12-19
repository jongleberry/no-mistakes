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


review this before i merge

```ts
// e2e/layout-overflow.spec.ts
import { expect, test } from "@playwright/test";
import { seedNote } from "./fixtures/notes";

test("notes page has no horizontal overflow on mobile", async ({ page }) => {
  await seedNote({
    title: "Hello",
    summary: "Short note",
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/notes");
  const overflows = await page.evaluate(
    () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
  );
  expect(overflows).toBe(false);
});
```
