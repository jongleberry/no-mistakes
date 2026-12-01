import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

declare function getPredicate(): SQLStatement;
declare const registry: Record<string, SQLStatement>;

export function callArm(flag: boolean) {
  const q = sql`SELECT u.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append(") u ON TRUE ");
  q.append(flag ? sql`WHERE u.id > 0` : getPredicate());
  return query(q);
}

export function memberArm(flag: boolean, key: string) {
  const q = sql`SELECT u.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append(") u ON TRUE ");
  q.append(flag ? sql`WHERE u.id > 0` : registry[key]);
  return query(q);
}

export function logicalArm(flag: boolean, unknownPredicate: SQLStatement) {
  const q = sql`SELECT u.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append(") u ON TRUE ");
  q.append(flag && sql`WHERE u.id > 0` || unknownPredicate);
  return query(q);
}
