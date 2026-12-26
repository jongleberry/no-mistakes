import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED } from "../spread-fragments.mts";

declare const PLAIN_TAIL: any;

// The copy inside the nested function reads its source across the function
// boundary, so a member write anywhere on the object makes what the copy
// captured unproven even though the use never leaves the function.
export async function copyInsideNested() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    const copy = options;
    await query(filtered(copy)); // GAP
  }
  options.filter = PLAIN_TAIL;
  await run();
}

// Without a member write the copy sees the one object the declaration made,
// so the use inside the nested function still reads its exact lock.
export async function copyInsideNestedUnmutated() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    const copy = options;
    await query(filtered(copy)); // LOCK
  }
  await run();
}

// A computed destructuring key evaluates in pattern order, before the
// properties after it read: one that writes makes what they captured
// unproven exactly as a writing default does.
export async function computedKeyMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const { [(options.filter = PLAIN_TAIL, "ignored")]: ignored, filter } = options;
  await query(filtered({ filter })); // GAP
}

// A write-free computed key changes nothing the later properties capture,
// so the destructured fragment still reads its exact lock.
export async function computedKeyPure() {
  const options = { filter: ACTIVE_LOCKED };
  const key = "ignored";
  const { [key]: ignored, filter } = options;
  await query(filtered({ filter })); // LOCK
}
