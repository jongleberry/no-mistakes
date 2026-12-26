import { query } from "@example/db";
import { filtered, nestedFiltered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// The assignment's right side reads filter before its own later property
// reassigns it, so the classification taken after the walk is not the value
// the property stored: what options holds is unproven.
export async function assignmentRhsOutOfOrder() {
  let filter: unknown = PLAIN_TAIL;
  let options: unknown;
  options = { filter, ignored: (filter = ACTIVE_LOCKED) };
  await query(filtered(options));  // GAP
}

// A container shares the one object behind every identifier stored in it:
// poisoning inner must reach outer, or the nested read keeps a fragment the
// object no longer holds.
export async function nestedSharedObject() {
  const inner = { filter: ACTIVE_LOCKED };
  const outer = { inner };
  inner.filter = PLAIN_TAIL;
  await query(nestedFiltered(outer));  // GAP
}

// The write-free twin keeps the exact lock.
export async function nestedSharedUnmutated() {
  const inner = { filter: ACTIVE_LOCKED };
  const outer = { inner };
  await query(nestedFiltered(outer));  // LOCK
}

// A loop target rebinds the binding once per iteration, so what it held
// before the loop is unproven after it.
export async function loopTargetRebinds() {
  let filter: unknown = ACTIVE_LOCKED;
  for (filter of [PLAIN_TAIL]) {
    break;
  }
  await query(filtered({ filter }));  // GAP
}
