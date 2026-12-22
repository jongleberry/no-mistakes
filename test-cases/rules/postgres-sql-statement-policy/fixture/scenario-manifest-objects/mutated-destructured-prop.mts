const SHARDS = { feeds: ["feed-topic"], posts: ["post-detail"] };
const { feeds } = SHARDS;
feeds.push("extra");
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
