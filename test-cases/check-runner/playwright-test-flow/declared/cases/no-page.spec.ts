import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("no-page", async ({ page }) => {
  await visit("/lake");
});
