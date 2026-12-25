import { expect, test } from "@playwright/test";

test("hoisted", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("hoisted-first")).toBeVisible();
});
