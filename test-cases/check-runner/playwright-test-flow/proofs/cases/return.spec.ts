import { test, expect } from "@playwright/test";

async function panel(tab, ready) {
  if (ready) {
    const tab = "shadow";
    console.log(tab);
  } else {
    await tab.getByRole("button").click();
  }
  const view = tab.locator("main");
  await expect(view).toBeVisible();
  return view;
}

test("common assertion and returned locator", async ({ page }) => {
  await page.goto("/home");
  const alias = await panel(page, true);
  await alias.click();
});

async function choose(tab, other, ready) {
  if (ready) return other;
  return tab;
}

test("early return can select another page", async ({ page, context }) => {
  const other = await context.newPage();
  await page.goto("/home");
  const selected = await choose(page, other, true);
  await selected.waitForURL("/home");
  await page.click("button");
});
