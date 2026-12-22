declare function loadIds(): string[];
const SHARDS = { feeds: ["feed-topic"], broken: loadIds() };
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
