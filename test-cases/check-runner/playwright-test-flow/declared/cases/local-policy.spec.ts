import { test } from "@playwright/test";
import { visitClick } from "./lib/nav";

test("local-policy", async ({ page }) => {
  await visitClick(page, "/a");
  await page.waitForURL("/a");
  await visitClick(page, "/private");
  await page.waitForURL("/private");
  await page.getByRole("link").click();
});
