import { SHARD_SCENARIO_IDS } from "./shards.mts";
const EXTRA_IDS = ["extra-id"] as const;
export const SCENARIO_MANIFEST = ["top-only", ...Object.values(SHARD_SCENARIO_IDS).flat(), ...EXTRA_IDS];
