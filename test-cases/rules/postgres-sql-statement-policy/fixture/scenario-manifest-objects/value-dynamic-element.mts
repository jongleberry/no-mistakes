declare function getId(): string;
const SHARDS = { feeds: ["feed-topic", getId()] };
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
