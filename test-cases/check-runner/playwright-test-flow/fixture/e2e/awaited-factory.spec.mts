import { buildRegistrar } from "../support/final-review.js";

const register = await buildRegistrar();
register("an awaited factory hides the registrar", async ({ page }) => {
  await page.goto("/orders");
});
