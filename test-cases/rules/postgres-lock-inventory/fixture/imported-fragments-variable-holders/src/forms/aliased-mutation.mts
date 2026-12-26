import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

declare const on: boolean;

// A copy shares the one object with its original: a mutation through either
// name reaches both, so the helper can no longer know what it holds.
export async function mutatedOriginal() {
  const options = { filter: ACTIVE_LOCKED };
  const copy = options;
  options.filter = PLAIN_TAIL;
  await query(filtered(copy));  // GAP
}

export async function mutatedCopy() {
  const options = { filter: ACTIVE_LOCKED };
  const copy = options;
  copy.filter = PLAIN_TAIL;
  await query(filtered(options));  // GAP
}

// A logical assignment keeps the old value or takes the new one.
export async function logicalAssigned() {
  let filter = ACTIVE_LOCKED;
  filter &&= PLAIN_TAIL;
  await query(filtered({ filter }));  // GAP
}

// Arms whose spread ordering disagrees: in one arm the spread may overwrite
// the fragment, so what the property holds is not certain.
export async function spreadOrdering() {
  const overrides = on ? { filter: PLAIN_TAIL } : {};
  const options = on
    ? { ...overrides, filter: ACTIVE_LOCKED }
    : { filter: ACTIVE_LOCKED, ...overrides };
  await query(filtered(options));  // GAP
}

// A nested function's assignment may never run, so it cannot overwrite what
// the outer variable holds.
export async function nestedWrite() {
  let filter = PLAIN_TAIL;
  function lockLater() {
    filter = ACTIVE_LOCKED;
  }
  await query(filtered({ filter }));  // GAP
}
