import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("namespace-shadow", async ({ page }) => {
  const desk = { visit: run };
  await desk.visit(page, "/private");
});
