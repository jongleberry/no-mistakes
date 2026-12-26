import { sql } from "@example/db";
import { lockTail } from "./lock-tail.mts";
import { packaged } from "@acme/fragments";

export const ACTIVE_LOCKED = sql`active FOR UPDATE`;
export const CALLED = lockTail();
export const PACKAGED = packaged;
export const PLAIN_LIMIT = 50;
