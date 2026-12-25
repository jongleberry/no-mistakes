import { expect, test } from "@playwright/test";

test("smoke", async ({ page }) => {
  await page.goto("/help");
  await page.goto("/cart");
  await expect(page.getByTestId("pay")).toBeVisible();
});
