import { expect, test } from "@playwright/test";

test("appended", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId(/^appended-first/)).toBeVisible();
});
