import { sql } from "@example/db";

export function filtered({ filter }) {
  return sql`SELECT id FROM members WHERE a = ${filter}`;
}
