import { MISSING_POSTS } from "./missing-posts.mts";
const SHARDS = { posts: MISSING_POSTS };
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
