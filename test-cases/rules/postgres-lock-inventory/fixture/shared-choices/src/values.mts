import { sql } from "@example/db";

export const id = 1;
export function locking() { return sql`FOR UPDATE`; }
export function remote(tree, tail) { return sql`SELECT id FROM members ${tail}`; }
export function toId(x) { return Number(x); }
export const share = sql`FOR SHARE`;
