const SHARDS = { feeds: ["feed-topic"], posts: ["post-detail"] };
SHARDS.feeds.push("extra");
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
