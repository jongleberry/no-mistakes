import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// An optional chain over a present receiver evaluates to the member
// exactly as the plain member does, so the callee receives the one object.
export async function optionalChainMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const box = { options };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clear(box?.options);
  await run();
  function clear(value) {
    value.filter = PLAIN_TAIL;
  }
}

// The unrelated-member twin keeps the exact lock: the chain over a
// receiver holding only another object leaves the captured one exact.
export async function optionalChainUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  const box = { other };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  clear(box?.other);
  await run();
  function clear(value) {
    value.filter = PLAIN_TAIL;
  }
}

// A let of the same name in a sibling function says nothing about this
// constant: mutability belongs to the binding, never to the name.
export async function siblingLetShadowingExact() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  await run();
}

export async function siblingLetUnrelated() {
  let options = 0;
  options += 1;
  void options;
}
