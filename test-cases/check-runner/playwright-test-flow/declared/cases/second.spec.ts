import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("second", async ({ page }) => {
  await visit(page, "/pond");
  await visit(page, "caption", "/private");
  await page.waitForURL("/private");
  await page.getByRole("button").click();
});
