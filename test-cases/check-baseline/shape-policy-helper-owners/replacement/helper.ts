import { sql } from "@example/db";

export function statement() {
  return sql`SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $1`;
}

import { execute } from "@example/executor";

execute(statement());
