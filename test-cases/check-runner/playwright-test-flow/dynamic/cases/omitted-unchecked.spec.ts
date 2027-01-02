import { test } from "./fixture";
import { omitted } from "./helpers";

test("omitted-unchecked", async ({ page }) => {
  await omitted(page);
  await page.getByRole("link").click();
});
