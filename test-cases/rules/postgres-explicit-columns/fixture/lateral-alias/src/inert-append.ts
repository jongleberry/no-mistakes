import { query } from "@example/db";
import sql from "sql-template-strings";

export function shadowedUndefinedBlocksNarrowing(undefined: string) {
  const q = sql`SELECT u.id, u.name FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append(undefined);
  q.append(") u ON TRUE");
  return query(q);
}

export function globalUndefinedKeepsNarrowing() {
  const q = sql`SELECT u.id, u.name FROM orders o JOIN LATERAL (`;
  q.append(undefined);
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}

export function nullAndBooleanAppendsKeepNarrowing() {
  const q = sql`SELECT u.id, u.name FROM orders o JOIN LATERAL (`;
  q.append(null);
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append(false);
  q.append(") u ON TRUE");
  return query(q);
}

export function loopNullAppendKeepsNarrowing(ids: number[]) {
  const q = sql`SELECT u.id, u.name FROM orders o JOIN LATERAL (SELECT * FROM users u WHERE u.id = o.user_id) u ON TRUE WHERE o.id IN (0`;
  for (const id of ids) {
    q.append(null);
  }
  q.append(")");
  return query(q);
}
