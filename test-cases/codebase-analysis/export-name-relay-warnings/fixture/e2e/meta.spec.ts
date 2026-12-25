import { test } from "@playwright/test";

test("meta page", async ({ page }) => {
  await page.goto("/meta");
});
