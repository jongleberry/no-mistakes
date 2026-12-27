import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A member target of a for-of loop stores each element into its receiver
// exactly as a destructuring assignment does: what the iterable holds, a
// write through the receiver reaches.
export async function iterableMemberTargetMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const box = {};
  for (box.value of [options]) {
    box.value.filter = PLAIN_TAIL;
  }
  await run();
}

// The unrelated-element twin keeps the exact lock: the same writes through
// a receiver holding only another object leave the captured one exact.
export async function iterableMemberTargetUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const box = {};
  for (box.value of [other]) {
    box.value.filter = PLAIN_TAIL;
  }
  await run();
}
