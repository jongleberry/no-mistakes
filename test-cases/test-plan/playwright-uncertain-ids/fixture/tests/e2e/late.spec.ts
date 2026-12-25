import { expect, test } from "@playwright/test";

test("late", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("late-fallback")).toBeVisible();
});
