import { test } from "@playwright/test";
import { visit, router } from "example-browser";

test("runtime destinations", async ({ page }) => {
  await visit(page, process.env.URL);
  await visit(page, buildPath());
  await router.open(process.env.URL, "/unrelated");
});
