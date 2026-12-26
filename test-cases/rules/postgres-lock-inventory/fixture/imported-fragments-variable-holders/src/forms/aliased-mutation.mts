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

declare function makeOptions(): { filter: unknown };

// A reassignment classified as a fragment object replaces the record; one
// that cannot be judged keeps the query unresolved rather than forgetting it.
export async function reassignedObject() {
  let options = { filter: PLAIN_TAIL };
  options = { filter: ACTIVE_LOCKED };
  await query(filtered(options));  // LOCK
}

export async function reassignedOpaque() {
  let options = { filter: PLAIN_TAIL };
  options = makeOptions();
  await query(filtered(options));  // GAP
}

// An assignment copy shares its object with the source exactly as a
// declaration copy does.
export async function assignmentAliased() {
  let options = { filter: PLAIN_TAIL };
  const source = { filter: ACTIVE_LOCKED };
  options = source;
  source.filter = PLAIN_TAIL;
  await query(filtered(options));  // GAP
}
