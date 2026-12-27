import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A spread expands to an unknown number of elements, so no binding position
// after one matches exactly: `copy` may be the one object `options` holds,
// and the mutation through it reaches the captured holder.
export async function spreadArrayDestructuringMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const [, copy] = [...[options, options]];
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing without mutation is
// precisely what the edges exist to leave exact.
export async function spreadArrayDestructuringPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const [, copy] = [...[options, options]];
  void copy;
  await run();
}

function clear(value: { filter: unknown }) {
  value.filter = PLAIN_TAIL;
}

// A plain assignment evaluates to its right side: `copy = options` hands
// the one object `options` holds to the callee exactly as the bare
// reference does.
export async function assignmentArgumentMutates() {
  const options = { filter: ACTIVE_LOCKED };
  let copy: { filter: unknown };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clear(copy = options);
  await run();
}

// The unrelated-assignment twin keeps the exact lock: the assignment
// evaluating to another object leaves the captured one exactly as it was.
export async function assignmentArgumentUnrelatedPure() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  let copy: { filter: unknown };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  clear(copy = other);
  await run();
}
