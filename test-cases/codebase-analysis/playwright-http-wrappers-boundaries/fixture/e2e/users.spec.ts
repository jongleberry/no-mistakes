import { expect, test } from "@playwright/test";
import { navigateTo } from "./navigation";

test("users render", async ({ page }) => {
  await navigateTo(page, "/users");
  await expect(page.getByRole("heading", { name: "Users" })).toBeVisible();
});
