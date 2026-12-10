import { test } from "../support/registrars";

test("a different project", async ({ page }) => {
  await page.goto("/orders");
});
