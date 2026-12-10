import { test as scenario } from "../../../../check-runner/playwright-test-flow/fixture/support/registrars";

scenario("handled by the Rust check", async ({ page }) => {
  await page.goto("/orders");
});
