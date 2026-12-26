import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A destructuring assignment replaces the binding: the executed query is
// lock-free, so nothing may be read.
export async function destructuringReassignment() {
  let filter: unknown = ACTIVE_LOCKED;
  ({ filter } = { filter: PLAIN_TAIL });
  await query(filtered({ filter }));  // GAP
}

// An assignment can introduce a fragment into a binding that has no holder
// yet, or recreate one a plain overwrite ended.
export async function assignedFragmentIntroduced() {
  let filter: unknown;
  filter = ACTIVE_LOCKED;
  await query(filtered({ filter }));  // LOCK
}

export async function assignedFragmentRecreated() {
  const plain = true;
  let filter: unknown = ACTIVE_LOCKED;
  filter = plain;
  filter = ACTIVE_LOCKED;
  await query(filtered({ filter }));  // LOCK
}

// Destructuring from a poisoned object leaves the property unproven.
export async function destructuredFromUnreadable() {
  const options = { filter: PLAIN_TAIL };
  options.filter = ACTIVE_LOCKED;
  const { filter } = options;
  await query(filtered({ filter }));  // GAP
}

// A nested function runs after the reassignment, so the lock its query reads
// is the lock-free replacement, not the fragment captured at declaration.
export async function capturedAfterReplacement() {
  let filter: unknown = ACTIVE_LOCKED;
  async function run() {
    await query(filtered({ filter }));  // GAP
  }
  filter = PLAIN_TAIL;
  await run();
}
