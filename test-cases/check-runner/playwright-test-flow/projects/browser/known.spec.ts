import { test } from "../registrar";

test("opens an order", async ({ page }) => {
  await page.goto("/orders");
});
