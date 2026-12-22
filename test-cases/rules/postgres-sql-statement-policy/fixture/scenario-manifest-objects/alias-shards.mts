const INTERNAL_SHARDS = {
  feeds: ["feed-home", "feed-topic"],
  posts: ["post-detail"],
} as const;

export { INTERNAL_SHARDS as EXPORTED_ALIAS };
export const CONST_ALIAS = INTERNAL_SHARDS;
