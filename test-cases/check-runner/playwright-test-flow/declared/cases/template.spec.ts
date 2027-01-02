import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("template", async ({ page }) => {
  await visit(page, 7, `/private/${id}`);
});
