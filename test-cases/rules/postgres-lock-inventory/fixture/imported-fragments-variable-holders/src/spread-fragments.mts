import { sql } from "@example/db";
import { lockTail } from "./lock-tail.mts";
import { packaged } from "@acme/fragments";

export const ACTIVE_LOCKED = sql`active FOR UPDATE`;
export const CALLED = lockTail();
export const PACKAGED = packaged;
export const PLAIN_LIMIT = 50;
export const SECOND_LOCKED = sql`second FOR UPDATE`;
export const PLAIN_TAIL = sql`active`;

// An exported mutable binding may receive its fragment after the
// declaration: what an importer reads is what the assignment installs.
export let LATE_LOCKED: unknown;
LATE_LOCKED = sql`late FOR UPDATE`;

// The same exported mutable write through object destructuring must leave the
// same fragment evidence for an importer as the direct assignment above.
export let filter: unknown;
({ filter } = { filter: sql`destructured FOR UPDATE` });

// A nested binding shadowing the exported mutable one cannot reach the
// module scope: the fragment assignment inside the function installs
// nothing an importer may read, so the export stays an ordinary scalar.
export let SHADOWED = 10;
export function shadowedInstall() {
  let SHADOWED: unknown;
  SHADOWED = sql`shadowed FOR UPDATE`;
  void SHADOWED;
}
