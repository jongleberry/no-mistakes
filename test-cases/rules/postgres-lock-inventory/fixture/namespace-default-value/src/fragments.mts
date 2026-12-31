import { sql } from "@example/db";
export const PAGE_SIZE = 10;
export const LOCK = sql`FOR UPDATE`;
export const options = { lock: LOCK };
