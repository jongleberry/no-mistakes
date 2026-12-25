import { expect, test } from "@playwright/test";

test("getter", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("getter-fallback")).toBeVisible();
});
