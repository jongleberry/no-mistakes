import { query, sql } from "@example/db";
import { addConditions } from "./filters";

export async function runHandedBuilders() {
  const handed = sql`SELECT id FROM handed_items`;
  addConditions(handed);
  await query(handed);

  const aliased = sql`SELECT id FROM aliased_orders`;
  const copy = aliased;
  addConditions(copy);
  await query(aliased);

  const localOnly = sql`SELECT id FROM local_accounts`;
  localOnly.append(sql` WHERE active = true`);
  await query(localOnly);

  const reused = sql`SELECT id FROM reused_events`;
  await query(reused);
  await query(reused);

  const afterExec = sql`SELECT id FROM after_shipments`;
  await query(afterExec);
  addConditions(afterExec);
}
