import { test } from "@playwright/test";

test.describe("@smoke outer suite", registerOrders);

function registerOrders() {
  const open = () => {
    test("opens the orders page", async ({ page }) => {
      await page.goto("/orders");
    });
  };
  test.describe("inner suite", open);
}
