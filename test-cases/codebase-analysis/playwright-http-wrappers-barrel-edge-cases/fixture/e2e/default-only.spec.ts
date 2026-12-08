import { test } from "@playwright/test";

test("default only page", async ({ page }) => {
  await page.goto("/default-only");
});
