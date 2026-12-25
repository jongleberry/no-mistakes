import { expect, test } from "@playwright/test";

test("own", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("own-kept")).toBeVisible();
  await expect(page.getByTestId("own-suffixed")).toBeVisible();
});
