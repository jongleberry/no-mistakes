import { test } from "@playwright/test";
import { visit } from "./lib/nav";

test("native destination", async ({ page }) => {
  await page.goto("/bay");
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});

test("unchecked native navigation", async ({ page }) => {
  await visit(page, "/bay");
  await page.goto("/private");
  await page.getByRole("link").click();
});

test("native reload", async ({ page }) => {
  await page.reload();
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});
