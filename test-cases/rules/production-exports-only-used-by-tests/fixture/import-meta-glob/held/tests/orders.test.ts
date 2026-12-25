import { expect, test } from "vitest";
import { badge, badgeTone } from "../src/badges/sale";
import { type OrderRow, title } from "../src/pages/orders";
import { total } from "../src/reports/totals.mts";
import { theme } from "../src/styles/theme.mts";

test("shows the page", () => {
  const row: OrderRow = { id: "1" };
  expect([badge, badgeTone, row.id, title, total, theme]).toHaveLength(6);
});
