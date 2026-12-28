import { sql } from "@example/db";

export const page = 2;
export const lock = sql`FOR UPDATE`;
export function remote(tree, value) { return sql`SELECT id FROM members ${value}`; }
