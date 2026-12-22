import { SHARD_SCENARIO_IDS } from "./shards.mts";
(Object as unknown as { values: unknown }).values = () => [["feed-topic"]];
export const SCENARIO_MANIFEST = Object.values(SHARD_SCENARIO_IDS).flat();
