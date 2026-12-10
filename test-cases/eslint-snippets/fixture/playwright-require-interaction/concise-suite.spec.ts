import { test } from "@playwright/test";

const registerOrders = () =>
  test("opens orders", async ({ page }) => {
    await page.goto("/orders");
  });

test.describe("orders suite", registerOrders);
