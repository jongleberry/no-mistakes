import { test } from "@playwright/test";
import { visitForward } from "./lib/nav";

test("local-unknown-action", async ({ page }) => {
  await visitForward(page, "/a");
  await page.waitForURL("/a");
});
