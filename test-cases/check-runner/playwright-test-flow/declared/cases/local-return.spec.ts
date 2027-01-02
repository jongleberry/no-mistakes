import { test } from "@playwright/test";
import { visitOpaque } from "./lib/nav";

test("local-return", async ({ page }) => {
  const r = await visitOpaque(page, "/a");
  await page.waitForURL("/a");
  await r.click();
});
