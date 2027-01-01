import { test } from "./fixture";
import { fallback } from "./helpers";

test("fallback-unchecked", async ({ page }) => {
  await fallback(page);
  await page.getByRole("link").click();
});
