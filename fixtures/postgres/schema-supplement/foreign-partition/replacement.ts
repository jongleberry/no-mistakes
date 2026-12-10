import { query, sql } from "@example/db";

export async function readEvents() {
  await query(sql`SELECT id FROM events`);
  await query(sql`SELECT id FROM isolated`);
}
