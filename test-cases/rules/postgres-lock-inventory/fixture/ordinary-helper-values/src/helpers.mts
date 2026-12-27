import { sql } from "@example/db";
export function helper(value) {
  return sql`SELECT id FROM members WHERE id = ${value}`;
}
