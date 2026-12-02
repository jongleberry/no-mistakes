import { expect, test } from "@playwright/test";

test("opens three pages", async ({ page }) => {
  await expect(page.getByRole("heading")).toBeVisible();
  await page.goto("/settings");
  expect(await page.getByRole("heading").isVisible()).toBe(true);
  await page.goto("/account");
  await expect(page).toHaveURL("/account");
  await page.goto("/orders");
});
