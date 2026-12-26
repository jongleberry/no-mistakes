import * as fragments from "./constants.mts";
import { ACTIVE_LOCKED } from "./constants.mts";
import { lockClause } from "./builders.mts";

// An export that aliases, calls or wraps an imported name may stand for a
// fragment the scan cannot follow, beside plain locals of the same shape.
export const LOCK_ALIAS = ACTIVE_LOCKED;
export const LOCK_BUILT = lockClause();
export const LOCAL_SIZE = 50;
export const PLAIN_WRAP = { size: 50 };
export const LOCKS = { active: ACTIVE_LOCKED };
export const LOCK_LIST = [ACTIVE_LOCKED];
export const LOCK_COND = PLAIN_WRAP.size > 0 ? ACTIVE_LOCKED : LOCK_ALIAS;
declare const override: unknown;
export const LOCK_NULLISH = override ?? ACTIVE_LOCKED;
export const LOCK_OR = override || ACTIVE_LOCKED;
export const LOCK_AND = override && ACTIVE_LOCKED;
export const { ACTIVE_LOCKED: LOCK_PICKED } = fragments;
export const { size: PLAIN_SIZE } = PLAIN_WRAP;
// A plain property beside a fragment one is not a fragment itself.
export const MIXED = { pageSize: 10, active: ACTIVE_LOCKED };
export const MIXED_SIZE = MIXED.pageSize;
