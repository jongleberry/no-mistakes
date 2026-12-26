import { sql } from "@example/db";

// A builder of another module: what it returns may hold a fragment.
export function lockClause() {
  return sql`active FOR UPDATE`;
}
