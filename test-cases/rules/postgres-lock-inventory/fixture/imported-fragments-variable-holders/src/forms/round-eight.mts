import { query } from "@example/db";
import { filtered, nestedFiltered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A write through a nested member reaches the shared object behind every
// holder of it, so what outer recorded is unproven after it.
export async function nestedMemberWrite() {
  const inner = { filter: ACTIVE_LOCKED };
  const outer = { inner };
  outer.inner.filter = PLAIN_TAIL;
  await query(nestedFiltered(outer));  // GAP
}

// A repeated property reads its last definition at runtime, so the first
// must not classify what the destructuring holds; the plain last definition
// here reports nothing, and the lock twin below pins which definition won.
export async function duplicatePropertyReadsLast() {
  const options = { filter: ACTIVE_LOCKED, filter: PLAIN_TAIL } as {
    filter: unknown;
  };
  const { filter } = options;
  await query(filtered({ filter }));
}

// The control twin reads the last definition's lock exactly.
export async function duplicatePropertyLastLock() {
  const options = { filter: PLAIN_TAIL, filter: ACTIVE_LOCKED } as {
    filter: unknown;
  };
  const { filter } = options;
  await query(filtered({ filter }));  // LOCK
}

// An update expression replaces what the binding held with a number, so the
// initializer's fragment is unproven after it.
export async function updateExpressionReplaces() {
  let filter: unknown = ACTIVE_LOCKED;
  filter++;
  await query(filtered({ filter }));  // GAP
}
