import { query } from "@example/db";
import sql from "sql-template-strings";

export function laterCteDoesNotHideEarlierPhysicalRead() {
  const q = sql`SELECT * FROM users WHERE id IN (`;
  q.append(sql`WITH users AS (SELECT 1 AS id) SELECT id FROM users`);
  q.append(")");
  return query(q);
}
