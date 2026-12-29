import { query } from "@example/db";
import { helper, importedLock } from "./helpers.mts";

export async function inline(flag) {
  const options = { lock: 1, page: 1 };
  options.lock = importedLock;
  await query(helper(flag ? options.lock : 1)); // GAP
  await query(helper({ lock: options.lock })); // GAP
  await query(helper(flag ? options.page : 1)); // CLEAN
  await query(helper({ lock: options.page })); // CLEAN
}
