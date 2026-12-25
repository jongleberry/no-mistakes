import { ACTIVE_LOCKED } from "./constants.mts";
import { lockClause } from "./builders.mts";

// The final review's high forms: an export that aliases or calls an imported
// name may stand for a fragment the scan cannot follow, beside a plain local.
export const LOCK_ALIAS = ACTIVE_LOCKED;
export const LOCK_BUILT = lockClause();
export const LOCAL_SIZE = 50;
