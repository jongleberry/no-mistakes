import { SHARD_SCENARIO_IDS } from "./shards.mts";
type Object = { tag: string };
export const SCENARIO_MANIFEST = Object.values(SHARD_SCENARIO_IDS).flat();
export type Sample = Object;
