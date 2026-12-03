import { test } from "@playwright/test";

test("tracks an awaited computed assignment target", async ({ page }) => {
  const target: Record<string, number> = {};
  target[String(await page.goto("/orders"))] = 1;
});

test("tracks an awaited assignment target inside a call", async ({ page }) => {
  const target: Record<string, number> = {};
  console.log((target[String(await page.goto("/settings"))] = 1));
});
