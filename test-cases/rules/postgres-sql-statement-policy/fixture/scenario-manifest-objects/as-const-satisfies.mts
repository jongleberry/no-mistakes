import { SHARD_SCENARIO_IDS } from "@shards/groups";
export const SCENARIO_MANIFEST = (Object.values(SHARD_SCENARIO_IDS as const).flat() as const) satisfies readonly string[];
