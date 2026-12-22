import { IMPORTED_POSTS } from "./leaf-posts.mts";
const LOCAL_FEEDS = ["feed-home", "feed-topic"] as const;
const SHORTHAND_IDS = ["short-id"] as const;
const ROWS = [{ id: "derived-id", active: true }] as const;
const DERIVED_IDS = ROWS.filter((row) => row.active).map((row) => row.id);
const SHARDS = {
  feeds: LOCAL_FEEDS,
  posts: IMPORTED_POSTS,
  SHORTHAND_IDS,
  mixed: [...LOCAL_FEEDS, "mixed-extra"],
  derived: DERIVED_IDS,
  "kebab-shard": ["kebab-id"],
  empty: [],
} as const;
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
