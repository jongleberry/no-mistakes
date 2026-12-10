import { test } from "@playwright/test";

test("waits for the orders destination", async ({ page }) => {
  await page.goto("/orders");
  await page.waitForURL("/orders");
});
