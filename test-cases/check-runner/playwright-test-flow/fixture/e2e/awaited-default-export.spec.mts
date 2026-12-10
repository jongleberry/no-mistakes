import { test as scenario } from "../support/registrars.js";

export default await (async () => {
  scenario("registers a test in an awaited default export", async ({ page }) => {
    await page.goto("/orders");
  });
})();
