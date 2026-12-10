import { test } from "@playwright/test";

test.describe(
  "orders",
  (() => {
    test("navigates without acting", async ({ page }) => {
      await page.goto("/orders");
    });
  }) satisfies () => void,
);

test.describe("orders with an uninspected suite body", () =>
  test("navigates from a concise suite callback", async ({ page }) => {
    await page.goto("/orders");
  }),
);
