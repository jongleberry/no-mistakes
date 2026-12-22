import { SHARD_SCENARIO_IDS } from "./shards.mts";
export const SCENARIO_MANIFEST = (Object.values(SHARD_SCENARIO_IDS).flat as (...a: number[]) => string[])(1, 2);
