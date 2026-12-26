import { query } from "@example/db";
import { anyOf, filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

declare const on: boolean;

// An assignment copy inside the nested function reads its source across the
// function boundary exactly as a declaration copy does, so a member write
// anywhere on the object makes what it captured unproven.
export async function assignmentCopyInsideNested() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    let copy: unknown;
    copy = options;
    await query(filtered(copy as { filter: typeof ACTIVE_LOCKED })); // GAP
  }
  options.filter = PLAIN_TAIL;
  await run();
}

// Without a member write the assignment copy sees the one object the
// declaration made, so the use inside the nested function still reads its
// exact lock.
export async function assignmentCopyInsideNestedUnmutated() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    let copy: unknown;
    copy = options;
    await query(filtered(copy as { filter: typeof ACTIVE_LOCKED })); // LOCK
  }
  await run();
}

// A conditional inside the nested function selects its holder across the
// function boundary exactly as copying it does: whichever arm the condition
// picks, a member write anywhere on the object makes the capture unproven.
export async function conditionalInsideNested() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    const copy = on ? options : options;
    await query(filtered(copy)); // GAP
  }
  options.filter = PLAIN_TAIL;
  await run();
}

// Without a member write the conditional still selects the one object the
// declaration made, so the use reads its exact lock.
export async function conditionalInsideNestedUnmutated() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    const copy = on ? options : options;
    await query(filtered(copy)); // LOCK
  }
  await run();
}

// A destructured array is the one array behind the source's property, not a
// copy of it, so a write into the shared array must reach the destructured
// binding exactly as it does for objects.
export async function destructuredSharedArray() {
  const parts = [ACTIVE_LOCKED];
  const box = { parts };
  const { parts: copy } = box;
  parts[0] = PLAIN_TAIL;
  await query(anyOf(copy)); // GAP
}

// The write-free twin keeps the exact lock.
export async function destructuredSharedArrayUnmutated() {
  const parts = [ACTIVE_LOCKED];
  const box = { parts };
  const { parts: copy } = box;
  await query(anyOf(copy)); // LOCK
}

// A delete evaluates in pattern order exactly as an assignment does, so a
// default that deletes a source property makes what the later properties
// captured unproven.
export async function deleteDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = delete options.filter, filter } = options;
  await query(filtered({ filter })); // GAP
}

// A write-free default leaves the later capture exact.
export async function deleteDefaultPure() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = 1, filter } = options;
  await query(filtered({ filter })); // LOCK
}
