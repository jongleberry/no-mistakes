# playwright-require-interaction

## Options

`allowTags` lists tags that opt out of the check. It defaults to `["@smoke"]`.
Use a tag in the test or suite title or in its `{ tag: ... }` details. Suite
tags apply to tests registered through a locally named suite callback.
Use `allowTags: []` to require interaction regardless of tags.

## Fix

Add a user action such as `click`, `fill`, or `press`. Opening the page,
inspecting it, and hovering leave the interaction requirement unsatisfied.

## Suppression

```ts
import { test } from "@playwright/test";

// no-mistakes-disable-next-line playwright-require-interaction -- load-only availability probe
test("opens the status page", async ({ page }) => {
  await page.goto("/status");
});
```

The lint also supports `no-mistakes-disable-line` and `no-mistakes-disable-file`.
