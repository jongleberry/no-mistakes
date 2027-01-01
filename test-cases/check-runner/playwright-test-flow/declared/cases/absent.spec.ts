import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("absent", async ({ page }) => {
  await visit(page);
});
