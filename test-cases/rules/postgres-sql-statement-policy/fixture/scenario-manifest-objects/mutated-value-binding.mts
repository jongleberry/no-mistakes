const FEEDS = ["feed-topic"];
FEEDS.push("extra");
const SHARDS = { feeds: FEEDS, posts: ["post-detail"] };
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
