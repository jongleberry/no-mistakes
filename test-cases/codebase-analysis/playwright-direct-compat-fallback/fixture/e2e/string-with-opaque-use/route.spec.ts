import { expect, test } from "@playwright/test";

test("checks compat fallback", async ({ page }) => {
  await page.goto("https://root.invalid/orders");
  await page.goto("https://nested.invalid/orders");
  await page.goto("https://direct.invalid/orders");
  await expect(page.getByTestId("root-btn")).toBeVisible();
  await expect(page.getByTestId("nested-btn")).toBeVisible();
  await expect(page.getByTestId("direct-btn")).toBeVisible();
  await expect(page.getByTestId("fallback-btn")).toBeVisible();
});
