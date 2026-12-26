import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

declare const on: boolean;

// A branch replacing the fragment with a plain identifier leaves the value
// unproven either way, so the query is unresolved rather than certain.
export async function branchPlainReplacement() {
  const plain = true;
  let filter: unknown = ACTIVE_LOCKED;
  if (on) filter = plain;
  await query(filtered({ filter }));  // GAP
}

// A conditional whose other arm cannot be classified still leaves the object
// unproven.
export async function conditionalPlainArm() {
  const options = on ? { filter: ACTIVE_LOCKED } : { filter: true };
  await query(filtered(options));  // GAP
}

// A mutation through a copy reaches the shared object even when the source
// name is shadowed at the mutation site.
export async function shadowedAliasMutation() {
  const source = { filter: ACTIVE_LOCKED };
  const copy = source;
  {
    const source = { filter: PLAIN_TAIL };
    void source;
    copy.filter = PLAIN_TAIL;
  }
  await query(filtered(copy));  // GAP
}

// The right side of an assignment runs before the store, so the nested query
// still sees the old value — the plain object, which reports nothing. The
// object afterwards carries the query result in a member, and a member whose
// value is unproven leaves the whole object unproven at the use.
export async function rhsSeesOldValue() {
  let options: { filter: unknown; ignored?: unknown } = { filter: PLAIN_TAIL };
  options = { filter: ACTIVE_LOCKED, ignored: await query(filtered(options)) };
  await query(filtered(options));  // GAP
}
