import { query } from "@example/db";

export async function runApp() {
  await query("/* plan-scenario: feed-topic */ SELECT DISTINCT id FROM feeds");
}
