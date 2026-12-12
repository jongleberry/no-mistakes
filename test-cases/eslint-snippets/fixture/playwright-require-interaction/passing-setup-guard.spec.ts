import { test } from "@playwright/test";

true && test.beforeEach(async () => {});

test("opens orders", async ({ page }) => {
  await page.goto("/orders");
});
