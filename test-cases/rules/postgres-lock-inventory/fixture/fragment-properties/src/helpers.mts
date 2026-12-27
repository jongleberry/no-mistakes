import { sql } from "@example/db";
import { PAGE, LIMIT, ORDER, NESTED, MAYBE } from "./config.mts";

export function page() { return sql`SELECT id FROM members LIMIT ${PAGE}`; }
export function limit() { return sql`SELECT id FROM members LIMIT ${LIMIT}`; }
export function order() { return sql`SELECT id FROM members ${ORDER}`; }
export function nested() { return sql`SELECT id FROM members ${NESTED}`; }
export function maybe() { return sql`SELECT id FROM members ${MAYBE}`; }

import DEFAULT, { THROUGH_ALIAS, THROUGH_SPREAD, COUNT, SIZE, UNKNOWN, KNOWN } from "./config.mts";
export function viaAlias() { return sql`SELECT id FROM members ${THROUGH_ALIAS}`; }
export function viaSpread() { return sql`SELECT id FROM members ${THROUGH_SPREAD}`; }
export function viaDefault() { return sql`SELECT id FROM members ${DEFAULT}`; }
export function viaUnknown() { return sql`SELECT id FROM members ${UNKNOWN}`; }
export function plain() { return sql`SELECT ${COUNT}, ${SIZE}, ${KNOWN}`; }
