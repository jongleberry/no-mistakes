import { test } from "@playwright/test";
import { assertExternal, unrelatedExternal } from "./external";

test("an unrelated imported call does not clear a navigation", async ({ page }) => {
  await page.goto("/orders");
  await unrelatedExternal();
});

test("an unawaited imported assertion does not clear a navigation", async ({ page }) => {
  await page.goto("/orders");
  void assertExternal(page);
});
