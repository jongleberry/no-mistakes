import { test } from "./fixture";
import { fallback } from "./helpers";

test("fallback-confirmed", async ({ page }) => {
  await fallback(page);
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});
