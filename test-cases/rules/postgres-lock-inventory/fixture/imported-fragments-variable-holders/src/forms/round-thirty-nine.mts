import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A destructuring initializer that is a member selection rebinds its names
// exactly as an identifier one does: what the selection holds is part of
// the root's properties.
export async function memberInitializerMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const box = { nested: { copy: options } };
  const { copy } = box.nested;
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock.
export async function memberInitializerPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const box = { nested: { copy: options } };
  const { copy } = box.nested;
  void copy;
  await run();
}

// A for-of binding receives the iterable's elements one at a time: the
// copy may hold what the array's elements hold.
export async function forOfBindingMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  for (const copy of [options]) {
    copy.filter = PLAIN_TAIL;
  }
  await run();
}

// The write-free twin keeps the exact lock.
export async function forOfBindingPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  for (const copy of [options]) {
    void copy;
  }
  await run();
}
