import { expect, test } from "@playwright/test";

test("defaulted", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("defaulted-own")).toBeVisible();
});
