import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A defaulted binding evaluates its default only when the source position
// is absent, so the copy may hold either object: the mutation through it
// reaches what the keyed source shares exactly as a plain binding's does.
export async function defaultedKeyBindingMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const { options: copy = null } = { options };
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing without mutation is
// precisely what the edges exist to leave exact.
export async function defaultedKeyBindingPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const { options: copy = null } = { options };
  void copy;
  await run();
}

// A positional default is the same binding: the copy may hold the array's
// element or the default, so both join its shares.
export async function defaultedElementBindingMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const [copy = null] = [options];
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock.
export async function defaultedElementBindingPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const [copy = null] = [options];
  void copy;
  await run();
}
