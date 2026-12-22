import { SHARD_SCENARIO_IDS } from "./shards.mts";
(SHARD_SCENARIO_IDS.feeds as unknown as string[]).push("extra");
export const SCENARIO_MANIFEST = Object.values(SHARD_SCENARIO_IDS).flat();
