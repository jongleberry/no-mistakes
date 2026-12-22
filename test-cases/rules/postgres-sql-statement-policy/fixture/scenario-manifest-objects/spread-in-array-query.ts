import { query } from "@example/db";

export async function runSpread() {
  await query("/* plan-scenario: top-only */ SELECT DISTINCT id FROM top_items");
  await query("/* plan-scenario: feed-topic */ SELECT DISTINCT id FROM feeds");
  await query("/* plan-scenario: extra-id */ SELECT DISTINCT id FROM extras");
}
