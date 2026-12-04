import { expect, test } from "@playwright/test";

test.beforeAll(async ({ page }) => {
  await page.goto("/ready");
  await page.getByRole("button", { name: "Start" }).click();
});

test("uses the prepared page", async ({ page }) => {
  await expect(page).toHaveTitle("Ready");
});
