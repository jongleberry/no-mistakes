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
