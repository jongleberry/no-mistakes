// no-mistakes-disable-file playwright-test-flow -- allows a navigation-only example
import { test } from "../support/registrars";

test("a suppressed file", async ({ page }) => {
  await page.goto("/orders");
});

test("a disabled incomplete flow", async ({ page }) => {
  await performInteraction(page);
});
