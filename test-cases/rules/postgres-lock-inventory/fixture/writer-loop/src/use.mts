import { query, sql } from "@example/db";
import { helper, importedNumber, importedLock } from "./helpers.mts";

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

export async function imported(flag) {
  const options = { lock: 1, page: 1, on: true };
  for (const o of [options]) {
    o.page = importedNumber;
    o.on = !flag;
    o.lock = importedLock;
  }
  await query(helper(options.page)); // CLEAN
  await query(helper(options.on)); // CLEAN
  await query(helper(options.lock)); // GAP
}
