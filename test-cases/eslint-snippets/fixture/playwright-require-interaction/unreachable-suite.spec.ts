import { test } from "@playwright/test";

function registerOrders() {
  test("loads orders", async ({ page }) => {
    await page.goto("/orders");
  });
}

test.describe("@smoke orders", registerOrders);
if (false) {
  test.describe("orders", registerOrders);
}
