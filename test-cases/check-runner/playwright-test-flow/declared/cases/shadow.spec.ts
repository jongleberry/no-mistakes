import { test, expect } from "@playwright/test";
async function visit(tab, path) { await tab.getByRole("button").click(); }

test("shadow", async ({ page }) => {
  await visit(page, "/private");
});
