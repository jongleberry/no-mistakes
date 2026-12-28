import { sql } from "@example/db";

export const DEFAULT_ID = 42;
export const LOCKED = sql`1 FOR UPDATE`;
