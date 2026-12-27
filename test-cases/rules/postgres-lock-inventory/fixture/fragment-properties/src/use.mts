import { query } from "@example/db";
import { page, limit, order, nested, maybe } from "./helpers.mts";

export async function read() {
  await query(page()); // CLEAN
  await query(limit()); // CLEAN
  await query(order()); // GAP
  await query(nested()); // GAP
  await query(maybe()); // GAP
}
