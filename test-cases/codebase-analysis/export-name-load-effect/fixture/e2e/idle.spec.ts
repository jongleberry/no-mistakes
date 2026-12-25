import { test } from "@playwright/test";

test("idle page", async ({ page }) => {
  await page.goto("/idle");
});
