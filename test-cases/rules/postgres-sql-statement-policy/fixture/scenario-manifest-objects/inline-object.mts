import { IMPORTED_POSTS } from "./leaf-posts.mts";
export const SCENARIO_MANIFEST = Object.values({
  feeds: ["feed-home", "feed-topic"],
  posts: IMPORTED_POSTS,
} as const).flat();
