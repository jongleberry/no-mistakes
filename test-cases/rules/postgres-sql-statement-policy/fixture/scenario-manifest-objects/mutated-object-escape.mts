declare function mutate(value: unknown): void;
const SHARDS = { feeds: ["feed-topic"], posts: ["post-detail"] };
mutate(SHARDS);
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
