import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A for-of head has no initializer, yet its destructuring defaults still
// evaluate when the position is absent: the copy may hold the default's
// object exactly as a declaration copy does.
export async function forOfDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  for (const { missing: copy = options } of [{}]) {
    copy.filter = PLAIN_TAIL;
  }
  await run();
}

// The unrelated-default twin keeps the exact lock: a default holding only
// another object leaves the captured one exactly as it was.
export async function forOfDefaultUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  for (const { missing: copy = other } of [{}]) {
    copy.filter = PLAIN_TAIL;
  }
  await run();
}
