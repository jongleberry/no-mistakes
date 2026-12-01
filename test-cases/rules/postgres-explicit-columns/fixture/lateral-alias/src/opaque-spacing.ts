import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function spreadAppendInProjection(columns: SQLStatement[]) {
  const q = sql`SELECT o.id`;
  q.append(...columns);
  q.append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}

export function orderBySplitAcrossLines(order: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(sql`) u ON TRUE ORDER
BY`);
  q.append(order);
  return query(q);
}

export function groupByThenBlockComment(group: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(sql`) u ON TRUE GROUP BY /* columns follow */`);
  q.append(group);
  return query(q);
}
