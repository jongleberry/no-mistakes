import { test } from "./fixture";

test("plain-confirmed", async ({ page }) => {
  await page.goto("/bay");
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});
