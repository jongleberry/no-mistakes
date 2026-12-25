import { expect, test } from "@playwright/test";

test("tab", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("tab-home")).toBeVisible();
  await expect(page.getByTestId("tab-other")).toBeVisible();
});
