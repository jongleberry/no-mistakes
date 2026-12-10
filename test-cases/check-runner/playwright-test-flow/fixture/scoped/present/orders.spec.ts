import { expect, test } from "@playwright/test";

test("checks the orders page", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("button").click();
});
