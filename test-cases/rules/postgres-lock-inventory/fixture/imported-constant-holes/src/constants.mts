import { sql } from "@example/db";
export const ACTIVE_LOCKED = sql`active FOR UPDATE`;
export const MAX_PAGE_SIZE = 100;
export const PLAIN_TEXT = "plain text";
