import { expect, test } from "@playwright/test";

test("cart", async ({ page }) => {
  await page.goto("http://localhost:3000/cart?step=2");
  await expect(page).toHaveTitle("Cart");
});
