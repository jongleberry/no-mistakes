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
