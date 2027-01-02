import { test } from "./fixture";
import { destructure } from "./helpers";

test("destructure-unchecked", async ({ page }) => {
  await destructure(page);
  await page.getByRole("link").click();
});
