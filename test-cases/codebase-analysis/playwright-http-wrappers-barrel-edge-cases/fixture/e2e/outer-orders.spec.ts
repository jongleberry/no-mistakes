import { test } from "@playwright/test";

test("outer orders page", async ({ page }) => {
  await page.goto("/outer-orders");
});
