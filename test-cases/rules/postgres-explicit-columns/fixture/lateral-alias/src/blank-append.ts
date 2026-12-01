import { query } from "@example/db";
import sql from "sql-template-strings";

export function blankAppendKeepsNarrowing() {
  const q = sql`SELECT u.id, u.name FROM orders o JOIN LATERAL (`;
  q.append(sql``);
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append("   ");
  q.append(") u ON TRUE");
  return query(q);
}
