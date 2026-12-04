import { expect, test } from "@playwright/test";

test("accepts an assertion after a nested awaited click", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/orders"),
    await Promise.all([await page.getByRole("link", { name: "Orders" }).click()]),
    await expect(page).toHaveTitle("Orders"),
  ]);
});
