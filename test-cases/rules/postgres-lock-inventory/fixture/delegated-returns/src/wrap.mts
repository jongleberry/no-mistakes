import { sql } from "@example/db";

export function wrap(x) {
  return sql`active ${x}`;
}
