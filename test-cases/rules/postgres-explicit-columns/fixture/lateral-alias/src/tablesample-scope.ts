import { query } from "@example/db";

export function tablesampleArgumentReadsOuterRow() {
  return query(`SELECT u.id FROM orders o
    JOIN LATERAL (SELECT * FROM users WHERE id = o.user_id) u ON TRUE
    WHERE EXISTS (SELECT 1 FROM posts u, comments c TABLESAMPLE SYSTEM (pct(u)))`);
}
