export const SHARD_SCENARIO_IDS = {
  feeds: ["feed-home", "feed-topic"],
  posts: ["post-detail"],
} as const satisfies Record<string, readonly string[]>;
