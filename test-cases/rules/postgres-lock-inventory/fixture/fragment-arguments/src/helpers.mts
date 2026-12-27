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

import { FROM_PATTERN, COUNT } from "./choices.mts";
export function pattern() { return sql`SELECT id FROM members ${FROM_PATTERN}`; }
export function count() { return sql`SELECT id FROM members LIMIT ${COUNT}`; }
export function interpolate(value) { return sql`SELECT id FROM members ${value}`; }

import { FROM_KEY, FROM_REST, FIRST, FROM_TAIL, DEFAULTED } from "./choices.mts";
export function keyed() { return sql`SELECT id FROM members ${FROM_KEY}`; }
export function rest() { return sql`SELECT id FROM members ${FROM_REST.lock}`; }
export function first() { return sql`SELECT id FROM members ${FIRST}`; }
export function tail() { return sql`SELECT id FROM members ${FROM_TAIL[0]}`; }
export function defaulted() { return sql`SELECT id FROM members LIMIT ${DEFAULTED}`; }

import { FALLBACK, MIXED } from "./choices.mts";
export function fallback() { return sql`SELECT id FROM members ${FALLBACK}`; }
export function mixed() { return sql`SELECT id FROM members ${MIXED}`; }

import { DYNAMIC, PARAMETER } from "./choices.mts";
export function dynamicLock() { return sql`SELECT id FROM members ${DYNAMIC}`; }
export function parameterLock() { return sql`SELECT id FROM members ${PARAMETER}`; }
export function limit(page: number) { return sql`SELECT id FROM members LIMIT ${page}`; }

import { CREATED, CREATED_PAGE, INHERITED, OWN } from "./choices.mts";
export function created() { return sql`SELECT id FROM members ${CREATED.lock}`; }
export function inherited() { return sql`SELECT id FROM members ${INHERITED}`; }
export function own() { return sql`SELECT id FROM members LIMIT ${OWN} OFFSET ${CREATED_PAGE}`; }

import { FROM_METHOD } from "./choices.mts";
export function viaMethod() { return sql`SELECT id FROM members ${FROM_METHOD.lock}`; }

import { IDENTITY, UNWRAPPED } from "./choices.mts";
export function identityLock() { return sql`SELECT id FROM members ${IDENTITY.lock}`; }
export function unwrappedLock() { return sql`SELECT id FROM members ${UNWRAPPED.lock}`; }

import { ASSIGNED, RENAMED, ELEMENT, ASSIGNED_PAGE } from "./choices.mts";
export function assigned() { return sql`SELECT id FROM members ${ASSIGNED}`; }
export function renamed() { return sql`SELECT id FROM members ${RENAMED}`; }
export function element() { return sql`SELECT id FROM members ${ELEMENT}`; }
export function assignmentPage() { return sql`SELECT id FROM members LIMIT ${ASSIGNED_PAGE}`; }

import { WRITTEN, STILL_PLAIN, VIA_ALIAS, VIA_DYNAMIC } from "./choices.mts";
export function written() { return sql`SELECT id FROM members ${WRITTEN}`; }
export function stillPlain() { return sql`SELECT id FROM members LIMIT ${STILL_PLAIN}`; }
export function viaAlias() { return sql`SELECT id FROM members ${VIA_ALIAS}`; }
export function viaDynamic() { return sql`SELECT id FROM members ${VIA_DYNAMIC}`; }

import { WRITTEN_NESTED } from "./choices.mts";
export function writtenNested() { return sql`SELECT id FROM members ${WRITTEN_NESTED}`; }

import { COMPUTED_PATH } from "./choices.mts";
export function computedPath() { return sql`SELECT id FROM members ${COMPUTED_PATH}`; }

import { RETURNED, WRITE_ONLY } from "./choices.mts";
export function returned() { return sql`SELECT id FROM members ${RETURNED.lock}`; }
export function writeOnly() { return sql`SELECT id FROM members ${WRITE_ONLY}`; }
