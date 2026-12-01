import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function ternaryAppendWithUnknownArm(columns: SQLStatement, wide: boolean) {
  const q = sql`SELECT o.id`;
  q.append(wide ? sql`, o.total` : columns);
  q.append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}

export function logicalAppendWithUnknownSide(columns: SQLStatement) {
  const q = sql`SELECT o.id`;
  q.append(columns || sql`, o.total`);
  q.append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}
