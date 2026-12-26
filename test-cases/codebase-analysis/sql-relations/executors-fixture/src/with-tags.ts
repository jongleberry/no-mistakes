import { query, sql } from "@example/db";
import { otherSql } from "@example/other";

export async function runWithTags(id: string, tbl: string) {
  await query(sql`SELECT id FROM items WHERE id = ${id}`);
  await query(sql`SELECT id FROM ${tbl}`);
  await query("SELECT id FROM orders");
  await query(otherSql`SELECT id FROM ghost_untrusted`);
  const appended = sql`SELECT id FROM accounts`;
  appended.append(sql` WHERE active = true`);
  await query(appended);
}
