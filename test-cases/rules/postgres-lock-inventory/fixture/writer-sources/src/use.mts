import { query, sql } from "@example/db";
import { helper, importedLock, importedNumber } from "./helpers.mts";

function set(options, value) { options.lock = value; }
function imported(options) { options.lock = importedLock; }
function scalar(options) { options.lock = importedNumber; }
const number = 2;

export async function inputs(unknown) {
  const first = { lock: 1, page: 1 };
  set(first, sql`FOR UPDATE`);
  await query(helper(first.lock)); // GAP
  await query(helper(first.page)); // CLEAN
  const second = { lock: 1 };
  imported(second);
  await query(helper(second.lock)); // GAP
  const third = { lock: 1 };
  set(third, 2);
  set(third, number);
  set(third, importedNumber);
  scalar(third);
  await query(helper(third.lock)); // CLEAN
  const fourth = { lock: 1 };
  set(fourth, unknown);
  await query(helper(fourth.lock)); // GAP
  const fifth = { lock: 1 };
  set(fifth, importedLock);
  await query(helper(fifth.lock)); // GAP
  await query(sql`SELECT id FROM members FOR SHARE`); // LOCK
}

function overwrite(options, value) {
  value = sql`FOR UPDATE`;
  options.lock = value;
}

export async function reassigned() {
  const options = { lock: 1 };
  overwrite(options, 2);
  await query(helper(options.lock)); // GAP
}
