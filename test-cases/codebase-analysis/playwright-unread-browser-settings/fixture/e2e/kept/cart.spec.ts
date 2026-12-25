import { expect, test } from "@playwright/test";

test("pay on the payment site", async ({ page }) => {
  await page.goto("/cart");
  await page.getByTestId("pay").click();
  await page.waitForURL("https://checkout.example.com/pay");
  await expect(page).toHaveTitle("Payment");
});

test("help", async ({ page }) => {
  await page.goto("/help");
  await expect(page).toHaveTitle("Help");
});
