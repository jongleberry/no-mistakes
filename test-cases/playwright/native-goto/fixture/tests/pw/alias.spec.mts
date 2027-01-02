import { test } from "@playwright/test";

test("alias", async ({ page }) => {
  const p = page;
  await p.goto("/red");
});
