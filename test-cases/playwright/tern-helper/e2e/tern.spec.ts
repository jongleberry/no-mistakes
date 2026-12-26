import { expect, test } from "@playwright/test";
import { visit } from "./visit";

test("roost", async ({ page }) => {
  await visit(page);
  await expect(page.getByRole("heading")).toHaveText("Roost");
});

test("nest", async ({ page }) => {
  await page.goto("/nest");
  await expect(page.getByRole("heading")).toHaveText("Nest");
});
