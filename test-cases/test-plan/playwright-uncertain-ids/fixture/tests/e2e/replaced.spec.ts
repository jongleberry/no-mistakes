import { expect, test } from "@playwright/test";

test("replaced", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("drafted-first")).toBeVisible();
});
