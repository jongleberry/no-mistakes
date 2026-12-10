import { test } from "@playwright/test";

test("starts waiting for the orders destination", async ({ page }) => {
  await page.goto("/orders");
  page.waitForURL("/orders");
});
