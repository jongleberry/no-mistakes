import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

test("relative path", async ({ page }) => {
  const path = "../settings";
  await navigateTo(page, path);
});
