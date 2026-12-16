import { query } from "@example/db";
import { report } from "./queries.ts";

function table(family: string) {
  switch (family) {
    case "new": return "orders";
    default: return "archived_orders";
  }
}

export function run(family: string) {
  query(report());
  query(`SELECT DISTINCT id FROM ${table(family)}; SELECT DISTINCT id FROM users`);
}

function projection(family: string) {
  switch (family) {
    case "new": return "id";
    default: return "DISTINCT id";
  }
}

export function optionalDistinct(family: string) {
  query(`SELECT ${projection(family)} FROM orders`);
}
