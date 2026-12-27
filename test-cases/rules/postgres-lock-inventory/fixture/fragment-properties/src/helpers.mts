import { sql } from "@example/db";
import { PAGE, LIMIT, ORDER, NESTED, MAYBE } from "./config.mts";

export function page() { return sql`SELECT id FROM members LIMIT ${PAGE}`; }
export function limit() { return sql`SELECT id FROM members LIMIT ${LIMIT}`; }
export function order() { return sql`SELECT id FROM members ${ORDER}`; }
export function nested() { return sql`SELECT id FROM members ${NESTED}`; }
export function maybe() { return sql`SELECT id FROM members ${MAYBE}`; }
