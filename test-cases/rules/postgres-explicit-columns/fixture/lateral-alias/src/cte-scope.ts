import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function cteScopeEndsWhenDerivedTableCloses(filter: SQLStatement) {
  const q = sql`SELECT id, name FROM (`;
  q.append(sql`WITH users AS (SELECT id, name FROM users)
  SELECT id, name FROM users) t UNION ALL `);
  q.append(sql`SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function cteStillInScopeInsideOpenDerivedTable(filter: SQLStatement) {
  const q = sql`SELECT t.id FROM (`;
  q.append(sql`WITH loaded AS (SELECT id FROM orders) SELECT id FROM (`);
  q.append(sql`SELECT * FROM loaded`);
  q.append(sql`) inner_t) t`);
  q.append(filter);
  return query(q);
}

export function cteScopeEndsInsideTheStarsOwnPiece(filter: SQLStatement) {
  const q = sql`SELECT id, name FROM (`;
  q.append(sql`WITH users AS (SELECT id, name FROM users)
  SELECT id, name FROM users`);
  q.append(sql`) t UNION ALL SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function opaquePieceMayCloseTheScope(filter: SQLStatement) {
  const q = sql`SELECT id, name FROM (`;
  q.append(sql`WITH users AS (SELECT id, name FROM users)
  SELECT id, name FROM users`);
  q.append(filter);
  q.append(sql`SELECT * FROM users`);
  return query(q);
}

export function rawHoleMayCloseTheScope(tail: string) {
  const q = sql`SELECT id, name FROM (`;
  q.append(sql`WITH users AS (SELECT id, name FROM users)
  SELECT id, name FROM users`);
  q.append(" WHERE TRUE " + tail);
  q.append(sql`SELECT * FROM users`);
  return query(q);
}
