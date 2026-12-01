import { expect, test } from "@playwright/test";
import { navigateTo } from "./navigation";

test("catalog renders", async ({ page }) => {
  await navigateTo(page, "/catalog?sort=title");
  await expect(page.getByRole("heading", { name: "Catalog" })).toBeVisible();
});
