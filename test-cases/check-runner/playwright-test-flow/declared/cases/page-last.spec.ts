import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("page-last", async ({ page }) => {
  await visit("/private", page);
});
