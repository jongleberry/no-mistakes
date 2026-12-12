import { test } from "@playwright/test";

process.env.CI && test.beforeEach(async () => {});

test("opens orders", async ({ page }) => {
  await page.goto("/orders");
});
