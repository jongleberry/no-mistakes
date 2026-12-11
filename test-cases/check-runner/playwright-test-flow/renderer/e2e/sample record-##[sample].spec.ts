import { test } from "../registrar";

test("opens orders", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button").click();
});
