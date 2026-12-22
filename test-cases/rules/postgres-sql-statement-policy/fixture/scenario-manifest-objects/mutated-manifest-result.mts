import { SHARD_SCENARIO_IDS } from "./shards.mts";
export const SCENARIO_MANIFEST = Object.values(SHARD_SCENARIO_IDS).flat();
SCENARIO_MANIFEST.push("extra");
