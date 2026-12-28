import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

test("literal", async ({ page }) => {
  await navigateTo(page, "/settings");
});
