const SHARDS = { feeds: [["feed-topic"]] } as const;
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
