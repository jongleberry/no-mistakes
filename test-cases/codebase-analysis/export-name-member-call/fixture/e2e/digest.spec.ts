import { test } from "@playwright/test";

test("digest page", async ({ page }) => {
  await page.goto("/digest");
});
