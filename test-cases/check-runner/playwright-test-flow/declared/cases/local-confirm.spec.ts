import { test } from "@playwright/test";
import { visit } from "./lib/nav";

test("local-confirm", async ({ page }) => {
  await visit(page, "/a");
  await page.getByRole("link").click();
});
