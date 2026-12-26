import { sql } from "@example/db";

export function lockTail() {
  return sql`tail FOR UPDATE`;
}
