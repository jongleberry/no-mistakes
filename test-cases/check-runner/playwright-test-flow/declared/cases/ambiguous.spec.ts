import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("ambiguous", async ({ page, context }) => {
  const tab = await context.newPage();
  await visit(page, tab, "/lake");
});
