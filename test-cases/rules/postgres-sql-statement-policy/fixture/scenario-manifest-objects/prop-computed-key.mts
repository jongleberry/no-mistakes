const KEY = "feeds";
const SHARDS = { [KEY]: ["feed-topic"] };
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
