import { expect, test } from "@playwright/test";

test("help", async ({ page }) => {
  await page.goto("http://localhost:3000/help");
  await expect(page.getByTestId("contact")).toBeVisible();
});
