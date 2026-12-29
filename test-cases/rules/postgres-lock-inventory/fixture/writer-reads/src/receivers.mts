import { query, sql } from "@example/db";
import { helper, importedLock } from "./helpers.mts";

export async function nested() {
  const options = { inner: { lock: 1, page: 1 } };
  options.inner.lock = importedLock;
  await query(helper(options.inner.lock)); // GAP
  await query(helper(options.inner.page)); // CLEAN

  const inner = { lock: 1, page: 1 };
  const other = { inner };
  other.inner.lock = importedLock;
  await query(helper(other.inner.lock)); // GAP
  await query(helper(other.inner.page)); // CLEAN
}

export async function initial(flag) {
  const options = { lock: importedLock, page: 1 };
  if (flag) options.lock = 1;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
}
