import { query } from "@example/db";

export function lockRows(table: string, ids: string[]) {
  return query(`SELECT id FROM ${table} WHERE id = ANY($1::uuid[]) ORDER BY id FOR UPDATE`, [ids]);
}
