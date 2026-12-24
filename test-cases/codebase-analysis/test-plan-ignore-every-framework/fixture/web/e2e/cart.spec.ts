import { expect, test } from "@playwright/test";

test("e2e", async ({ page }) => {
  await expect(page).toHaveTitle("Cart");
});
