import { test as ambiguous } from "./providers";
import { test as known } from "./alternate";
import { wrap } from "./adapter";
import { test, expect } from "@playwright/test";

ambiguous("multiple exports", async ({ page }) => {
  await page.goto("/");
});
const wrapped = wrap(test);
wrapped("unknown factory", async ({ page }) => {
  await page.goto("/");
});
known("ordinary extension", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveURL("/");
  await page.getByText("Continue").click();
});
