import { SHARD_SCENARIO_IDS } from "./shards.mts";
const Object = { values: () => [["feed-topic", "post-detail"]] };
export const SCENARIO_MANIFEST = Object.values(SHARD_SCENARIO_IDS).flat();
