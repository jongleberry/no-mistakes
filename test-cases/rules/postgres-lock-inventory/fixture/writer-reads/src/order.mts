import { query } from "@example/db";
import { helper, importedLock, importedNumber } from "./helpers.mts";

export async function order() {
  const options = { lock: 1, page: 1 };
  options.page = importedNumber;
  const page = options.page;
  await query(helper(page)); // CLEAN
  await query(helper(options.lock)); // CLEAN
  options.lock = importedLock;
  await query(helper(options.lock)); // GAP
}

export async function repeated(rows) {
  const options = { lock: 1 };
  for (const row of rows) {
    await query(helper(options.lock)); // GAP
    options.lock = importedLock;
  }
}

export async function captured() {
  const options = { lock: 1 };
  async function run() {
    await query(helper(options.lock)); // GAP
  }
  options.lock = importedLock;
  await run();
}
