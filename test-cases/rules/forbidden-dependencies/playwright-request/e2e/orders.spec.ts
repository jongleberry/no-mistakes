import { test } from "@playwright/test";

test("orders", async ({ page }) => {
  await page.request.get("/orders");
});
