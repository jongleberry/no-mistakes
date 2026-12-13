import { test } from "@playwright/test";

test("orders", async ({ page }) => {
  await page.goto("/orders");
  await page.getByTestId("orders").click();
});
