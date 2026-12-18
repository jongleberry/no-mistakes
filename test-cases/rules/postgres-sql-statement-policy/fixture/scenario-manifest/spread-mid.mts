import type { Unused } from "./nowhere.mts";
import { type Gone, LEAF_IDS } from "./spread-leaf.mts";

export type MidId = (typeof MID_IDS)[number];
export { type MidId as MidAlias };
export const { unrelated } = { unrelated: 1 };

export const MID_IDS = [...LEAF_IDS, "mid-a"] satisfies readonly string[];
