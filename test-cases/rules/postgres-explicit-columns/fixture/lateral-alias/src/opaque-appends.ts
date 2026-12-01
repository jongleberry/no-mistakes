import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function opaqueInsideParentheses(ids: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE WHERE o.id IN (");
  q.append(ids);
  return query(q);
}

export function opaqueAfterOrderBy(order: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE ORDER BY");
  q.append(order);
  return query(q);
}

export function opaqueAfterGroupBy(group: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE GROUP BY");
  q.append(group);
  return query(q);
}

export function opaqueAfterTrailingComma(more: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE ORDER BY o.id,");
  q.append(more);
  return query(q);
}

export function trailingFilterBlocksNarrowing(extra: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE WHERE o.id > 0");
  q.append(extra);
  return query(q);
}
