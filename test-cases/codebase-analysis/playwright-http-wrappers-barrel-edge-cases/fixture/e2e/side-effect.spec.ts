import { test } from "@playwright/test";

test("side effect page", async ({ page }) => {
  await page.goto("/side-effect");
});
