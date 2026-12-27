import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

declare const on: boolean;

// An inline array's elements share their own sources positionally exactly
// as an inline object's properties do by key: `copy` is the one object
// `options` holds, so the mutation through it reaches the captured holder.
export async function inlineArrayDestructuringMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const [copy] = [options];
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the positional sharing without
// mutation is precisely what the edges exist to leave exact.
export async function inlineArrayDestructuringPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const [copy] = [options];
  void copy;
  await run();
}

// A member write selecting its receiver through a conditional may target
// what either arm holds: both join the mutation roots exactly as a write on
// the bare receiver does.
export async function conditionalReceiverWriteMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  (on ? options : options).filter = PLAIN_TAIL;
  await run();
}

// The other-objects twin keeps the exact lock: the write targets what the
// selection's arms hold, so one naming only other objects leaves the
// captured one exactly as it was.
export async function conditionalReceiverWriteUnrelatedPure() {
  const options = { filter: ACTIVE_LOCKED };
  const left = { filter: PLAIN_TAIL };
  const right = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  (on ? left : right).filter = PLAIN_TAIL;
  await run();
}
