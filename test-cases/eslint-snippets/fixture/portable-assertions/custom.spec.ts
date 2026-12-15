import { test } from "browser-kit";
import { test as other } from "unrelated";
test("new tile", async ({ page }) => {
  await page.keyboard.press("Shift+Meta+N");
  await page.press("Meta+N", "Space");
  const action = () => page.keyboard.press("Meta+P");
  await action();
});
other("unrelated", async ({ page }) => {
  await page.keyboard.press("Meta+N");
});
