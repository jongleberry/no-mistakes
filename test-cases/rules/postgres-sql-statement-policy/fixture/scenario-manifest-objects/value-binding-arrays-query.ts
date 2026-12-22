import { query } from "@example/db";

export async function runValues() {
  await query("/* plan-scenario: feed-topic */ SELECT DISTINCT id FROM feeds");
  await query("/* plan-scenario: post-detail */ SELECT DISTINCT id FROM posts");
  await query("/* plan-scenario: short-id */ SELECT DISTINCT id FROM shorts");
  await query("/* plan-scenario: mixed-extra */ SELECT DISTINCT id FROM mixed");
  await query("/* plan-scenario: derived-id */ SELECT DISTINCT id FROM derived");
  await query("/* plan-scenario: kebab-id */ SELECT DISTINCT id FROM kebab");
}
