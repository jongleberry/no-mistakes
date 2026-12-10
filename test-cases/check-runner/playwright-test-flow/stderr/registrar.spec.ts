import { test } from "./missing\nfixture";

test("reports an unresolved import with a line break", async ({ page }) => {
  await page.goto("/orders");
});
