const SHARDS = {
  feeds: ["feed-home", "feed-topic"],
  posts: ["post-detail"],
} as const;
const copy = Object.values(SHARDS).flat();
copy.push("extra");
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
