import { sql } from "@example/db";

export const ACTIVE_LOCKED = sql`active FOR UPDATE`;
export const SECOND_LOCKED = sql`second FOR UPDATE`;
