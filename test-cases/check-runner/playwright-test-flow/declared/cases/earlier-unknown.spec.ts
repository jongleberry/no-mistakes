import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("earlier-unknown", async ({ page }) => {
  await visit(page, label(), "/private");
});
