import { sql } from "@example/db";
export function helper(value) { return sql`SELECT id FROM members ${value}`; }
export const importedLock = sql`FOR UPDATE`;
export const importedNumber = 2;
