import { test } from "@playwright/test";

test("catalog page", async ({ page }) => {
  await page.goto("/catalog");
});
