import { expect, test } from "@playwright/test";

test("plain", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("shadowed-constant")).toBeVisible();
  await expect(page.getByTestId("replaced-first")).toBeVisible();
});
