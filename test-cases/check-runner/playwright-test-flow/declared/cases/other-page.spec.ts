import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("other-page", async ({ page, context }) => {
  const tab = await context.newPage();
  await visit(tab, "/bay");
  await page.waitForURL("/bay");
  await page.getByRole("link").click();
});
