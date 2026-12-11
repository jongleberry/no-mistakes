import { query, sql } from "@example/db";

export async function readEvents() {
  await query(sql`SELECT id FROM loop_events`);
  await query(sql`SELECT id FROM commit_events`);
}
