import { expect, test } from "@playwright/test";

test("early", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("early-first")).toBeVisible();
});
