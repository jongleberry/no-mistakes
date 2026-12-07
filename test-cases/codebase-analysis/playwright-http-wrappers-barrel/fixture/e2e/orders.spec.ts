import { test } from "@playwright/test";

test("orders page", async ({ page }) => {
  await page.goto("/orders");
});
