import { IMPORTED_POSTS } from "./leaf-posts.mts";
(IMPORTED_POSTS as unknown as string[]).push("extra");
const SHARDS = { posts: IMPORTED_POSTS };
export const SCENARIO_MANIFEST = Object.values(SHARDS).flat();
