import { test } from "@playwright/test";

test("heading page", async ({ page }) => {
  await page.goto("/heading");
});
