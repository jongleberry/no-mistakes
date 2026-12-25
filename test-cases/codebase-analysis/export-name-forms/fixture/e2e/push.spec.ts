import { test } from "@playwright/test";

test("push page", async ({ page }) => {
  await page.goto("/push");
});
