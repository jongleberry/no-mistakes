const SHARDS = { feeds: "feed-topic", posts: ["post-detail"] } as const;
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
