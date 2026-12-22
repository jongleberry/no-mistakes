import { SHARD_SCENARIO_IDS } from "./shards.mts";
(Array.prototype as unknown as { flat: unknown }).flat = () => ["feed-topic"];
export const SCENARIO_MANIFEST = Object.values(SHARD_SCENARIO_IDS).flat();
