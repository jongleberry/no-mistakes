import { test } from "@playwright/test";
import { visit } from "./lib/nav";

test("custom fixture", async ({ page, client }) => {
  await visit(page, "/bay", client);
  await page.getByRole("link").click();
});

test("locator", async ({ page }) => {
  await visit(page, "/bay", page.getByRole("link"));
  await page.getByRole("link").click();
});
