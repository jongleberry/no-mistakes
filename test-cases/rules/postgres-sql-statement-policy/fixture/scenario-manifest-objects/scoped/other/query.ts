import { query } from "@example/db";

export async function runOther() {
  await query("/* plan-scenario: unlisted */ SELECT DISTINCT id FROM feeds");
}
