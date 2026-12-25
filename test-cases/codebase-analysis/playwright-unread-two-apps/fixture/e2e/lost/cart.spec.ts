import { test } from "@playwright/test";

test("cart", async ({ page }) => {
  await page.goto("/cart");
  await page.getByTestId("pay").click();
  await page.getByTestId("receipt").click();
});
