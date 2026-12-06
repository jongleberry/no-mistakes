import { expect, test } from "@playwright/test";

test.beforeAll(async ({ page }) => {
  await page.goto("/ready");
});

test("loads the prepared page", async ({ page }) => {
  await expect(page).toHaveTitle("Ready");
});
