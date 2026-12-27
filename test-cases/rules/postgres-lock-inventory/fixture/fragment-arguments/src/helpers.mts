import { sql } from "@example/db";
import { CHOICE, LOGICAL, INLINE, PLAIN } from "./choices.mts";
export function choice() { return sql`SELECT id FROM members ${CHOICE.lock}`; }
export function logical() { return sql`SELECT id FROM members ${LOGICAL.lock}`; }
export function inline() { return sql`SELECT id FROM members ${INLINE.lock}`; }
export function plain() { return sql`SELECT id FROM members LIMIT ${PLAIN}`; }

import { COMPUTED, LOCKS, SIZE, PAGE } from "./choices.mts";
export function computed() { return sql`SELECT id FROM members ${COMPUTED}`; }
export function array() { return sql`SELECT id FROM members ${LOCKS["0"].lock}`; }
export function sizes() { return sql`SELECT ${SIZE}, ${PAGE}`; }

import { ACCESSOR, REMOTE, VALUE } from "./choices.mts";
export function accessor() { return sql`SELECT id FROM members ${ACCESSOR}`; }
export function remote() { return sql`SELECT id FROM members ${REMOTE}`; }
export function pageQuery(page) { return sql`SELECT id FROM members LIMIT ${page} OFFSET ${VALUE}`; }
