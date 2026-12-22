import { SHARD_SCENARIO_IDS } from "./shards.mts";
export const SCENARIO_MANIFEST = ["top-only", ...Object.values(SHARD_SCENARIO_IDS).flat(2)];
