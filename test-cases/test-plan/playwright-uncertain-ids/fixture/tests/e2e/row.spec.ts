import { expect, test } from "@playwright/test";

test("row", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("row-empty")).toBeVisible();
});
