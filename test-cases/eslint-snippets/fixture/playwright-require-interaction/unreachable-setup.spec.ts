import { test } from "@playwright/test";

if (false) {
  test.beforeEach(async () => {});
}

if (true) {
  test.describe("reachable block", () => {
    test("opening orders needs an interaction", async ({ page }) => {
      await page.goto("/orders");
    });
  });
} else {
  test.beforeAll(async () => {});
}
