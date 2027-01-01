import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("spread", async ({ page }) => {
  await visit(page, ...routes);
});
