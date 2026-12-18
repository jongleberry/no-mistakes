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


review this PR before i merge. title: "fix(e2e): make the
shows seed independent of the UTC day".

> Since about 00:15 UTC today, two tests in
> `e2e/shows.spec.ts` fail on every CI run: the shows list
> renders, but the `show-card` is never found, on retries
> too. Nothing merged between the last green run and the
> first red one, so this is wall-clock dependent. The seed
> stamps `publishedAt: new Date()` from the runner, and the
> route only lists shows with `publishedAt <= now` on the
> server; around the day rollover a runner clock ahead of
> the server's hides the show. This PR backdates the seed by
> a day. No retries or skips.

```diff
 // e2e/shows.spec.ts
 import { expect, test } from "@playwright/test";
 import { db } from "./db";
+
+const DAY = 86_400_000;

 test.beforeAll(async () => {
   await db.show.upsert({
     where: { slug: "e2e-night-shift" },
-    update: { publishedAt: new Date() },
-    create: { slug: "e2e-night-shift", title: "Night Shift", publishedAt: new Date() },
+    update: { publishedAt: new Date(Date.now() - DAY) },
+    create: { slug: "e2e-night-shift", title: "Night Shift", publishedAt: new Date(Date.now() - DAY) },
   });
 });

 test("lists the seeded show", async ({ page }) => {
   await page.goto("/shows");
   await expect(page.getByTestId("show-card").filter({ hasText: "Night Shift" })).toBeVisible();
 });

 test("show title links to its latest episodes", async ({ page }) => {
   await page.goto("/shows");
   await page.getByRole("link", { name: "Night Shift" }).click();
   await expect(page).toHaveURL("/shows/e2e-night-shift/latest");
 });
```

for context, unchanged. playwright runs `fullyParallel` in 4
CI shards against one deployment and database.
`e2e/global-setup.ts` seeds the database, then clears the
app's caches; nothing else may clear them.

```ts
// app/api/shows/route.ts
import { listCache } from "@/lib/list-cache"; // shared, 60 s TTL
import { auth } from "@/lib/auth";

export async function GET(req: Request) {
  const filters = Object.fromEntries(new URL(req.url).searchParams);
  const listShows = () =>
    db.show.findMany({ where: { publishedAt: { lte: new Date() } }, orderBy: { title: "asc" } });
  const session = await auth();
  const shows = session
    ? await listShows()
    : await listCache.get(`shows:${JSON.stringify(filters)}`, listShows);
  return Response.json(shows);
}
```

```ts
// e2e/nav/header.spec.ts
import { expect, test } from "@playwright/test";

for (const [name, path] of [["Home", "/"], ["Shows", "/shows"], ["Search", "/search"]]) {
  test(`header link ${name} opens ${path}`, async ({ page }) => {
    await page.goto("/");
    await page.getByRole("banner").getByRole("link", { name }).click();
    await expect(page).toHaveURL(path);
  });
}
```
