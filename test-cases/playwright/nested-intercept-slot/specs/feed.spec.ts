import { test } from "@playwright/test";

test("feed", async ({ page }) => {
  await page.goto("/feed");
});
