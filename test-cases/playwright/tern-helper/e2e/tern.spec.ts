import { expect, test } from "@playwright/test";
import { visit, replaced } from "./visit";

test("skipped inside", async ({ page }) => {
  test.skip(true, "disabled");
  await visit(page);
});

test("fixed later", async ({ page }) => {
  test.fixme(true, "disabled");
  await visit(page);
});

test("changed binding", async ({ page }) => {
  await replaced(page);
});

test("roost", async ({ page }) => {
  await visit(page);
  await expect(page.getByRole("heading")).toHaveText("Roost");
});

test("nest", async ({ page }) => {
  await page.goto("/nest");
  await expect(page.getByRole("heading")).toHaveText("Nest");
});
