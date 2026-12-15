// no-mistakes-disable-file playwright-no-meta-chord, test-no-async-to-throw
import { test, expect } from "@playwright/test";

test("native shortcut", async ({ page }) => {
  await page.keyboard.press("Meta+B");
  expect(async () => page.title()).toThrow();
});
