import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("options", async ({ page }) => {
  await visit(page, "/lake", { extra: page });
});
