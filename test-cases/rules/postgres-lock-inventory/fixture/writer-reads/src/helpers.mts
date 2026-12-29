import { sql } from "@example/db";
export function helper(value) { return sql`SELECT id FROM members ${value}`; }
export const importedNumber = 2;
export const importedLock = sql`FOR UPDATE`;
export function whole(value) { return sql`SELECT id FROM members ${value.lock}`; }
