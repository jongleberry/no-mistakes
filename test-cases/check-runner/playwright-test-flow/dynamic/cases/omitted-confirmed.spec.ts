import { test } from "./fixture";
import { omitted } from "./helpers";

test("omitted-confirmed", async ({ page }) => {
  await omitted(page);
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});
