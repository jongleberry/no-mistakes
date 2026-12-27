import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A defaulted position supplies its own object when the source key is
// absent, whatever the initializer is: the copy may hold the default's
// object even when nothing the source holds connects them.
export async function identifierSourceDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const source = {};
  async function run() {
    await query(filtered(options)); // GAP
  }
  const { missing: copy = options } = source;
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing without mutation is
// precisely what the edges exist to leave exact.
export async function identifierSourceDefaultPure() {
  const options = { filter: ACTIVE_LOCKED };
  const source = {};
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const { missing: copy = options } = source;
  void copy;
  await run();
}

// Storing an object into another's property shares the receiver exactly as
// a copy shares its object: the write through the receiver reaches what it
// now holds.
export async function memberStoreMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const box = {};
  box.options = options;
  box.options.filter = PLAIN_TAIL;
  await run();
}

// The unrelated-store twin keeps the exact lock: the same writes through a
// receiver holding only another object leave the captured one exactly as it
// was — the store itself writes the receiver, so no write-free twin exists.
export async function memberStoreUnrelatedExact() {
  const options = { filter: ACTIVE_LOCKED };
  const other = { filter: PLAIN_TAIL };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const box = {};
  box.options = other;
  box.options.filter = PLAIN_TAIL;
  await run();
}
