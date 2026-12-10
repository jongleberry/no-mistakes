import { test } from "../support/registrars";
import { OrdersPage } from "../support/expansion-budget";

test("reports the expansion limit in a shallow branching page object", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.expand8();
});

test("reports the nesting limit independently of the expansion budget", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.deep7();
});
