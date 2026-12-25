import { test } from "@playwright/test";
import { CartPage } from "./pages/cart-page";

test("cart", async ({ page }) => {
  await new CartPage(page).open();
});
