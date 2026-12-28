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

export async function scalarReceivers() {
  const nullable = { page: null };
  nullable.page = importedNumber;
  await query(helper(nullable.page)); // CLEAN
  const options = { page: 1, lock: 1 };
  const alias = options;
  alias.page = importedNumber;
  await query(helper(alias.page)); // CLEAN
  alias.lock = importedLock;
  await query(helper(alias.lock)); // GAP
}

function setLock(target) {
  target.lock = importedLock;
}

export async function conditionalReceiver(flag) {
  const options = flag ? { lock: 1 } : { lock: 2 };
  setLock(options);
  await query(helper(options.lock)); // GAP
}
