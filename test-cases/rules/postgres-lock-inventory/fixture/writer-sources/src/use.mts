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

const NONE = -1;
function defaults(options, value = -1) { options.lock = value; }
function computed(options, page, flag) {
  options.page = page + 1;
  options.on = !flag;
}
async function count() { return 3; }

export async function ordinary(page, flag) {
  const fields = { page: 1, on: true };
  computed(fields, page, flag);
  await query(helper(fields.page)); // CLEAN
  await query(helper(fields.on)); // CLEAN
  const negative = { lock: 1 };
  set(negative, -1);
  await query(helper(negative.lock)); // CLEAN
  const missing = { lock: 1 };
  set(missing, undefined);
  await query(helper(missing.lock)); // CLEAN
  const named = { lock: 1 };
  set(named, NONE);
  await query(helper(named.lock)); // CLEAN
  const text = { lock: 1 };
  set(text, `page ${page}`);
  await query(helper(text.lock)); // CLEAN
  const kind = { lock: 1 };
  set(kind, typeof page);
  await query(helper(kind.lock)); // CLEAN
  const empty = { lock: 1 };
  set(empty, void 0);
  await query(helper(empty.lock)); // CLEAN
  const numeric = { lock: 1 };
  set(numeric, Number(page));
  await query(helper(numeric.lock)); // CLEAN
  const string = { lock: 1 };
  set(string, String(page));
  await query(helper(string.lock)); // CLEAN
  const size = { lock: 1 };
  set(size, [page].length);
  await query(helper(size.lock)); // CLEAN
  const date = { lock: 1 };
  set(date, new Date());
  await query(helper(date.lock)); // CLEAN
  const choice = { lock: 1 };
  set(choice, flag ? 1 : -1);
  await query(helper(choice.lock)); // CLEAN
  const fallback = { lock: 1 };
  set(fallback, (flag ? null : 2) ?? 1);
  await query(helper(fallback.lock)); // CLEAN
  const result = { lock: 1 };
  set(result, await count());
  await query(helper(result.lock)); // CLEAN
  const addition = { lock: 1 };
  set(addition, importedLock + 1);
  await query(helper(addition.lock)); // GAP
  const mixed = { lock: 1 };
  set(mixed, flag ? 1 : importedLock);
  await query(helper(mixed.lock)); // GAP
  const omitted = { lock: 1 };
  defaults(omitted);
  await query(helper(omitted.lock)); // CLEAN
}

export async function shadowed(undefined, Number) {
  const first = { lock: 1 };
  set(first, undefined);
  await query(helper(first.lock)); // GAP
  const second = { lock: 1 };
  set(second, Number(1));
  await query(helper(second.lock)); // GAP
}

export async function more(values) {
  const rows = [1, 2];
  const length = { lock: 1 };
  set(length, rows.length);
  await query(helper(length.lock)); // CLEAN
  const fragment = sql`FOR UPDATE`;
  const sum = { lock: 1 };
  set(sum, 1 + fragment);
  await query(helper(sum.lock)); // GAP
  const spread = { lock: 1 };
  defaults(spread, ...values);
  await query(helper(spread.lock)); // GAP
}

export async function composed() {
  const sum = { page: 1 };
  computed(sum, sql`FOR UPDATE`, false);
  await query(helper(sum.page)); // GAP
}
