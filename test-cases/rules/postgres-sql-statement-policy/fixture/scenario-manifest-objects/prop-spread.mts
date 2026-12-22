const OTHER = { feeds: ["feed-topic"] } as const;
const SHARDS = { ...OTHER, posts: ["post-detail"] } as const;
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
