import { test } from "@playwright/test";

test("opens an order", async ({ page }) => {
  await page.goto("/orders");
});
