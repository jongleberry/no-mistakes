import { expect, test } from "@playwright/test";

test("accepts an assertion on a described locator", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading").describe("Orders heading")).toBeVisible();
});
