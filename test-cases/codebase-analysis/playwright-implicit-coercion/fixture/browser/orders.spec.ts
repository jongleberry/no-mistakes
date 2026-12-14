import { test } from "@playwright/test";

test("visits orders", async ({ page }) => {
  await page.goto("/orders");
});
