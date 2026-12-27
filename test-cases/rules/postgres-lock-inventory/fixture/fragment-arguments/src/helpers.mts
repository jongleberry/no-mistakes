import { sql } from "@example/db";
import { CHOICE, LOGICAL, INLINE, PLAIN } from "./choices.mts";
export function choice() { return sql`SELECT id FROM members ${CHOICE.lock}`; }
export function logical() { return sql`SELECT id FROM members ${LOGICAL.lock}`; }
export function inline() { return sql`SELECT id FROM members ${INLINE.lock}`; }
export function plain() { return sql`SELECT id FROM members LIMIT ${PLAIN}`; }
