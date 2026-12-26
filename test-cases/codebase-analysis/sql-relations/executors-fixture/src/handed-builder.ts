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

export async function runInterpolatedBuilders(id: string) {
  const handedWhere = sql`WHERE active = true`;
  addConditions(handedWhere);
  await query(sql`SELECT id FROM handed_interpolated_orders ${handedWhere}`);

  const handedCond = sql`active = true`;
  addConditions(handedCond);
  await query(sql`SELECT id FROM handed_where_invoices WHERE ${handedCond}`);

  const wrappedCond = sql`WHERE open = true`;
  addConditions(wrappedCond);
  const wrappedQuery = sql`SELECT id FROM handed_wrapped_tickets ${wrappedCond}`;
  await query(wrappedQuery);

  addConditions(id);
  await query(sql`SELECT id FROM plain_bind_customers WHERE id = ${id}`);

  const localWhere = sql`WHERE archived = false`;
  localWhere.append(sql` AND active = true`);
  await query(sql`SELECT id FROM local_interpolated_projects ${localWhere}`);
}
