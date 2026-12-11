import { query, sql } from "@example/db";

export async function readEvents() {
  await query(sql`SELECT id FROM dropped_events`);
  await query(sql`SELECT id FROM detached_events`);
  await query(sql`SELECT id FROM created_events`);
  await query(sql`SELECT id FROM attached_events`);
}
