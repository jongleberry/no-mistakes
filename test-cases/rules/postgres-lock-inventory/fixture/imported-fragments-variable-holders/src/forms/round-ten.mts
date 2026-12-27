import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

declare const on: boolean;

// Repeated properties merge by their runtime-effective last definitions:
// the arms disagree on what filter holds, so the read is unproven.
export async function conditionalRepeatedMerge() {
  const options = on
    ? ({ filter: PLAIN_TAIL, filter: ACTIVE_LOCKED } as { filter: unknown })
    : ({ filter: ACTIVE_LOCKED, filter: PLAIN_TAIL } as { filter: unknown });
  await query(filtered(options));  // GAP
}

// The agreeing twin keeps its exact lock.
export async function conditionalRepeatedAgreeing() {
  const options = on
    ? ({ filter: PLAIN_TAIL, filter: ACTIVE_LOCKED } as { filter: unknown })
    : ({ filter: ACTIVE_LOCKED } as { filter: unknown });
  await query(filtered(options));  // LOCK
}

// A destructured object is the one object behind the source's property, so
// poisoning the shared object must reach the copy.
export async function destructuredSharedObject() {
  const inner = { filter: ACTIVE_LOCKED };
  const outer = { inner };
  const { inner: copy } = outer;
  inner.filter = PLAIN_TAIL;
  await query(filtered(copy));  // GAP
}

// The write-free twin keeps the exact lock.
export async function destructuredSharedUnmutated() {
  const inner = { filter: ACTIVE_LOCKED };
  const outer = { inner };
  const { inner: copy } = outer;
  await query(filtered(copy));  // LOCK
}
