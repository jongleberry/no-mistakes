import { expect, test } from "@playwright/test";

test("looped", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("looped-none")).toBeVisible();
});
