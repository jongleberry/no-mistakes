import { test } from "@playwright/test";

const wing = (id: string) => `/wing/${id}`;

test("helper", async ({ page }) => {
  await page.goto(wing("silver"));
});

test("literal", async ({ page }) => {
  await page.goto("/wing/silver");
});

test("shadow", async ({ page }) => {
  const wing = (id: string) => `/other/${id}`;
  await page.goto(wing("silver"));
});

test("transformed", async ({ page }) => {
  await page.goto(wing("silver").replace("/wing/", "/other/"));
});
