import { expect, test } from "@playwright/test";
import { navigateTo } from "./navigation";

test("catalog renders", async ({ page }) => {
  await navigateTo(page, "/catalog");
  await expect(page.getByRole("heading", { name: "Catalog" })).toBeVisible();
});
