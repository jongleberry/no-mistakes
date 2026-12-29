import { query, sql } from "db";
export async function find(predicate: unknown) {
  await query(sql`SELECT id FROM uploads WHERE ${predicate}`);
}
