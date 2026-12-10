import { test as scenario } from "../support/registrars";

export default (() => {
  scenario("registers a test while evaluating a default export", async ({ page }) => {
    await page.goto("/orders");
  });
})();
