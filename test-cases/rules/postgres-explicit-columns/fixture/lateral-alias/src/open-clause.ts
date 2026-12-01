import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function openOn(extra: SQLStatement) {
  const q = sql`SELECT u.id, u.name FROM orders o
    JOIN LATERAL (SELECT * FROM users u WHERE u.id = o.user_id) u ON`;
  q.append(extra);
  return query(q);
}

export function openWhere(extra: SQLStatement) {
  const q = sql`SELECT posts.id FROM orders
    CROSS JOIN LATERAL (SELECT selected.* FROM posts selected WHERE selected.user_id = orders.user_id LIMIT 1) posts WHERE`;
  q.append(extra);
  return query(q);
}

export function openOnWholeRow(extra: SQLStatement) {
  const q = sql`SELECT u.* FROM orders o
    JOIN LATERAL (SELECT * FROM users WHERE id = o.user_id) u ON`;
  q.append(extra);
  return query(q);
}

export function interpolatedFilter(filter: string) {
  return query(`SELECT u.id, u.name FROM orders o
    JOIN LATERAL (SELECT * FROM users WHERE id = o.user_id ${filter}) u ON TRUE`);
}

export function interpolatedFilterOuterStar(filter: string) {
  return query(`SELECT * FROM orders o
    JOIN LATERAL (SELECT * FROM posts WHERE user_id = o.user_id ${filter}) p ON TRUE`);
}
