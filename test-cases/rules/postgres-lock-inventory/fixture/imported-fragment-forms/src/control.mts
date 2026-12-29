import { query } from "@example/db";
import { filtered, localText, shadowBuilder, shadowPair, untagged } from "./helpers.mts";
import { ACTIVE_LOCKED, PLAIN, OTHER } from "./fragments.mts";

export async function loop(on: boolean, remaining: number) {
  let filter = PLAIN;
  let next = OTHER;
  while (remaining-- > 0) {
    if (on) {
      filter = next;
    }
    next = ACTIVE_LOCKED;
  }
  await query(filtered({ filter })); // GAP
  await query(untagged({ filter })); // GAP
}

export async function overwrite(on: boolean) {
  let filter = ACTIVE_LOCKED;
  if (on) filter = PLAIN;
  else filter = OTHER;
  await query(filtered({ filter })); // GAP
  await query(untagged({ filter })); // GAP
}

export async function twice(on: boolean) {
  let filter = PLAIN;
  if (on) {
    filter = ACTIVE_LOCKED;
    filter = OTHER;
  }
  await query(filtered({ filter })); // GAP
  await query(untagged({ filter })); // GAP
}

export async function cases(on: boolean) {
  let filter = ACTIVE_LOCKED;
  switch (on) {
    case true:
      filter = PLAIN;
      break;
    default:
      filter = OTHER;
  }
  await query(filtered({ filter })); // GAP
  await query(untagged({ filter })); // GAP
}

export async function caught(on: boolean) {
  let filter = PLAIN;
  try {
    if (on) throw new Error();
  } catch {
    filter = ACTIVE_LOCKED;
    filter = OTHER;
  }
  await query(filtered({ filter })); // GAP
  await query(untagged({ filter })); // GAP
}

export async function finalWrite(on: boolean) {
  let filter = ACTIVE_LOCKED;
  try {
    if (on) filter = OTHER;
  } finally {
    filter = PLAIN;
  }
  await query(filtered({ filter }));
  await query(untagged({ filter })); // GAP
}

export async function local(fragments) {
  await query(shadowPair({ fragments, filter: PLAIN })); // GAP
  await query(shadowBuilder({ fragments })); // GAP
  await query(localText({ fragments })); // GAP
}

export async function caughtTry(on: boolean) {
  let filter = PLAIN;
  try {
    filter = ACTIVE_LOCKED;
    if (on) throw new Error();
    filter = OTHER;
  } catch {
    filter = OTHER;
  }
  await query(filtered({ filter })); // GAP
  await query(untagged({ filter })); // GAP
}

export async function optional(on: boolean) {
  let filter = PLAIN;
  if (on) filter = ACTIVE_LOCKED;
  await query(filtered({ filter })); // LOCK
}
