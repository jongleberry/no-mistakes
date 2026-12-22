import { query } from "@example/db";

export async function runUnknown() {
  await query("/* plan-scenario: unlisted */ SELECT DISTINCT id FROM feeds");
}
