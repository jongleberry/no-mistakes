import { expect, test } from "@playwright/test";

test("help", async ({ page }) => {
  await page.goto("/help");
  await expect(page.getByTestId("contact")).toBeVisible();
});
