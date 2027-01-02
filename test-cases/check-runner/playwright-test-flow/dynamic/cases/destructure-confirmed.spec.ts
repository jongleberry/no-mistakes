import { test } from "./fixture";
import { destructure } from "./helpers";

test("destructure-confirmed", async ({ page }) => {
  await destructure(page);
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});
