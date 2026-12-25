import { expect, test } from "@playwright/test";

test("kind", async ({ page }) => {
  await page.goto(process.env.APP_URL!);
  await expect(page.getByTestId("kind-b")).toBeVisible();
});
