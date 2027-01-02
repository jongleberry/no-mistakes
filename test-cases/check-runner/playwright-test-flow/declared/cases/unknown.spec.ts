import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("unknown", async ({ page }) => {
  await visit(page, readPath());
  await page.waitForURL("/lake");
  await page.getByRole("link").click();
});
