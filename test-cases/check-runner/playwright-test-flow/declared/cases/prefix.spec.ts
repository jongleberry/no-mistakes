import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("uncertain prefix", async ({ page }) => {
  await visit(page, `label-${id}`, "/private");
  await page.waitForURL("/private");
  await page.getByRole("link").click();
});
