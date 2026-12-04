import { expect, test } from "@playwright/test";

test("reads the page once after navigation", async ({ page }) => {
  await page.goto("/orders");
  expect(await page.locator("main").ariaSnapshot()).toContain("Orders");
});
