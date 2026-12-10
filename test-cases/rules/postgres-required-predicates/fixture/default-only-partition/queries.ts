import { query, sql } from "@example/db";

export async function readEvents(accountId: string) {
  await query(sql`SELECT id FROM events WHERE account_id = ${accountId}`);
  await query(sql`SELECT id FROM ranged_events WHERE account_id = ${accountId}`);
  await query(sql`SELECT id FROM nested_events WHERE account_id = ${accountId}`);
}
