import { expect, test } from "@playwright/test";

test("hidden", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("hidden-save")).toBeVisible();
  await expect(page.getByTestId("hidden-drop")).toBeHidden();
});
