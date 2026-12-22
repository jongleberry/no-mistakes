import { CONST_ALIAS } from "./alias-shards.mts";

export const CHAINED_ALIAS = CONST_ALIAS satisfies Record<string, readonly string[]>;
