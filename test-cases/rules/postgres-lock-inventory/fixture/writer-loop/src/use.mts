import { query, sql } from "@example/db";
import { helper } from "./helpers.mts";

export async function loop() {
  const options = { lock: 1, page: 1 };
  for (const o of [options]) o.lock = sql`FOR UPDATE`;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
  await query(sql`SELECT id FROM members FOR SHARE`); // LOCK
}

export async function dynamic(value) {
  const options = { lock: 1, page: 1 };
  for (const o of [options]) o.lock = value;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
}
