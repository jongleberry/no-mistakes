import { expect, test } from "@playwright/test";
import { navigateTo } from "./navigation";

test("ignored route renders", async ({ page }) => {
  await navigateTo(page, "/ignored");
  await expect(page.getByRole("heading")).toBeVisible();
});
