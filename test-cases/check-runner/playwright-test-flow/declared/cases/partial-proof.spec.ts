import { test } from "@playwright/test";
import { prefix, twiceThenUnknown } from "./lib/nav";

test("earlier destination", async ({ page }) => {
  await prefix(page, "/bay");
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});

test("earlier unchecked navigation", async ({ page }) => {
  await twiceThenUnknown(page, "/bay");
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});
