import { SCALES, SOURCES } from "./derived-import-leaf.mts";

const DERIVED = SOURCES.filter((source) => source.published).flatMap((source) =>
  SCALES.map((scale) => `${source.name}-${scale}${source.live ? "" : "-offline"}`),
);

export const EXPLAIN_SCENARIO_IDS = [...DERIVED] as const;
