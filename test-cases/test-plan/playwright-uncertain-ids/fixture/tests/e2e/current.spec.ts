import { expect, test } from "@playwright/test";

test("current", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("current-first")).toBeVisible();
});
