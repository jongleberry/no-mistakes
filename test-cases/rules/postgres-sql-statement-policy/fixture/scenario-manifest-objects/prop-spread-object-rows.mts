const ROWS = [{ id: "feed-topic" }] as const;
const SHARDS = { feeds: [...ROWS] } as const;
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
