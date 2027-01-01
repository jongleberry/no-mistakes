import { test } from "@playwright/test";
import { fallthrough } from "./steps";

test("fallthrough", async ({ page }) => {
  await fallthrough(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
