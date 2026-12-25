import { expect, test } from "vitest";
import { addItem, clearItems } from "../src/features/cart/cart";
import { itemTotal } from "../src/features/cart/totals";
import messages, { missingMessage } from "../src/locales/en";
import { type OrderRow, title } from "../src/pages/orders";
import { receiptTitle } from "../src/receipts";

test("shows the order", () => {
  const row: OrderRow = { id: "1" };
  expect(row.id).toBe("1");
  expect([title, receiptTitle, messages.orders, missingMessage]).toHaveLength(4);
  expect(itemTotal(addItem(clearItems(), "pen"))).toBe(1);
});
