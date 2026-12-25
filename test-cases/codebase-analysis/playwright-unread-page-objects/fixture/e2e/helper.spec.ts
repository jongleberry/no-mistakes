import { test } from "@playwright/test";
import { openOrders } from "./support/open";

test("orders", async ({ page }) => {
  await openOrders(page);
});
