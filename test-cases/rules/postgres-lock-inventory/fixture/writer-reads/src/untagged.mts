import { query } from "@example/db";
import { helper, whole, importedLock, importedNumber } from "./helpers.mts";

export async function read() {
  const options = { lock: 1, page: 1, on: true };
  options.lock = importedLock;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
  await query(helper(options.on)); // CLEAN
  const lock = options.lock;
  await query(helper(lock)); // GAP
  {
    const { lock } = options;
    await query(helper(lock)); // GAP
  }
  const copy = { ...options };
  await query(helper(copy.lock)); // GAP
  await query(whole(options)); // GAP
}

export async function choice(flag) {
  const options = { lock: 1, page: 1 };
  options.lock = flag ? importedLock : 1;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
}

export async function alias() {
  const options = { lock: 1, page: 1 };
  const replacement = importedLock;
  options.lock = replacement;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
}

export async function logical(flag) {
  const options = { lock: 1, page: 1 };
  options.lock = flag && importedLock;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
}

export async function siblings(flag) {
  const options = { lock: 1, page: 1, on: true };
  options.lock = flag ? importedLock : 1;
  options.page = importedNumber;
  options.on = !flag;
  await query(helper(options.lock)); // GAP
  await query(helper(options.page)); // CLEAN
  await query(helper(options.on)); // CLEAN
}
