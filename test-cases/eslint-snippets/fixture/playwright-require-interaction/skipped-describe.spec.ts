import { test } from "@playwright/test";

if (false) {
  test.describe("orders", () => {
    test("opens orders", async ({ page }) => {
      await page.goto("/orders");
    });
  });
}
