import { expect, test } from "@playwright/test";

test("checks route and selector attribution", async ({ page }) => {
  await page.goto("https://stale.invalid/orders");
  await page.goto("https://root.invalid/orders");
  await page.goto("https://restored.invalid/orders");
  await expect(page.getByTestId("stale-btn")).toBeVisible();
  await expect(page.getByTestId("root-btn")).toBeVisible();
  await expect(page.getByTestId("restored-btn")).toBeVisible();
  await expect(page.getByTestId("fallback-btn")).toBeVisible();
});
