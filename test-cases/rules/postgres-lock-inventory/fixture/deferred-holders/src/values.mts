import { sql } from "@example/db";
export const ACTIVE_LOCKED = sql`active FOR UPDATE`;
export const PLAIN_TAIL = sql`active`;
