import { test as scenario } from "../support/registrars";

export default function registerOrders() {
  scenario("would register only if the factory were invoked", async ({ page }) => {
    await page.goto("/orders");
  });
}
