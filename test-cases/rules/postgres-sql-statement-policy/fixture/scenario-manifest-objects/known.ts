import { query } from "@example/db";

export async function runKnown() {
  await query("/* plan-scenario: feed-topic */ SELECT DISTINCT id FROM feeds");
  await query("/* plan-scenario: post-detail */ SELECT DISTINCT id FROM posts");
}
