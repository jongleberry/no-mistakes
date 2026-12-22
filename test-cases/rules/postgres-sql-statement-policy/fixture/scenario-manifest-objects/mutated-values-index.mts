const SHARDS = { feeds: ["feed-topic"], posts: ["post-detail"] };
Object.values(SHARDS)[0].push("extra");
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
