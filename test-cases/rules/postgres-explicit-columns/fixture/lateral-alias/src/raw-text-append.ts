import { query } from "@example/db";
import sql from "sql-template-strings";

export function concatenatedRawColumns(columns: string) {
  const q = sql`SELECT o.id`;
  q.append(", " + columns);
  q.append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}

export function templateRawColumns(columns: string) {
  const q = sql`SELECT o.id`;
  q.append(`, ${columns}`);
  q.append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}

export function boundValueStillNarrows(id: number) {
  const q = sql`SELECT u.id, u.name FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users u WHERE u.id = ${id}`);
  q.append(") u ON TRUE");
  return query(q);
}
