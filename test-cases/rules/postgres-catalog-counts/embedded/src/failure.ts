import { query } from "@example/db";

function table(family: string) {
  switch (family) {
    case "new": return "orders";
    default: return "archived_orders";
  }
}

export function run(family: string) {
  query(`SELECT DISTINCT id FROM orders;
    SELECT DISTINCT id FROM orders WHERE id =;
    SELECT id FROM orders`);
  query(`SELECT DISTINCT id FROM ${table(family)} WHERE id =`);
}
