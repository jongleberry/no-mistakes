import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("confirmed", async ({ page }) => {
  await visit(page, "/lake");
  await expect(page).toHaveURL("/lake");
  await page.getByRole("link").click();
});
