import { query } from "@example/db";
import { helper, importedNumber, importedLock } from "./helpers.mts";

export async function imported(flag) {
  const options = { lock: 1, page: 1, on: true };
  if (flag) options.lock = importedLock;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
  options.page = importedNumber;
  options.on = !flag;
  await query(helper(options.page)); // CLEAN
  await query(helper(options.on)); // CLEAN
}

export async function loop(flag) {
  const options = { lock: 1, page: 1, on: true };
  for (const o of [options]) {
    o.page = importedNumber;
    o.on = !flag;
    o.lock = importedLock;
  }
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
  await query(helper(options.on)); // CLEAN
}
