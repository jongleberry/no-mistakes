import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

test("TypeScript wrapper", async ({ page }) => {
  const path = "/settings";
  await navigateTo!(page, path);
});
