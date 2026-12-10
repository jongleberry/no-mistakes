import { test } from "@playwright/test";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Filter" }).click();
});

test("skips a helper", async ({ page }) => {
  await page.goto("/orders");
  await filterOrders(page);
});
