import { test } from "@playwright/test";

function registerOrders() {
  test("opens orders", async ({ page }) => {
    await page.goto("/orders");
  });
}

function registerSettings() {
  test("opens settings", async ({ page }) => {
    await page.goto("/settings");
  });
}

test.describe("@smoke orders", registerOrders);
registerOrders();

test.describe("@smoke settings", () => {
  test.describe("settings", registerSettings);
  registerSettings();
});

if (false) {
  registerSettings();
}
