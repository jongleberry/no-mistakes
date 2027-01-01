import { test } from "./fixture";

test("plain-unchecked", async ({ page }) => {
  await page.goto("/bay");
  await page.getByRole("link").click();
});
