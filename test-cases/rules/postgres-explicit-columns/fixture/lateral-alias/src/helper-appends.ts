import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function helperAppendsLateral() {
  const q = sql`WITH candidate AS MATERIALIZED (SELECT c.id, c.name`;
  q.append(sql`, counts.post_count`);
  appendFrom(q);
  q.append(sql` WHERE c.id IS NOT NULL) SELECT id, name, post_count FROM candidate`);
  return query(q);
}

function appendFrom(q: SQLStatement): void {
  q.append(sql` FROM post_counts counts
    JOIN LATERAL (SELECT * FROM users c WHERE c.id = counts.user_id) c ON TRUE`);
}

export function helperAppendsWholeRow() {
  const q = sql`SELECT o.id`;
  appendWholeRowFrom(q);
  return query(q);
}

function appendWholeRowFrom(q: SQLStatement): void {
  q.append(sql`, c.*`);
  q.append(sql` FROM orders o
    JOIN LATERAL (SELECT * FROM users c WHERE c.id = o.user_id) c ON TRUE`);
}

export function helperAppendsWholeRowInOnePiece() {
  const q = sql`SELECT o.id`;
  appendWholeRowSinglePiece(q);
  return query(q);
}

function appendWholeRowSinglePiece(q: SQLStatement): void {
  q.append(sql`, c.* FROM orders o
    JOIN LATERAL (SELECT * FROM users c WHERE c.id = o.user_id) c ON TRUE`);
}

export function helperHidesFilter(filter: SQLStatement) {
  const q = sql`SELECT c.id`;
  appendFilteredFrom(q, filter);
  return query(q);
}

function appendFilteredFrom(q: SQLStatement, filter: SQLStatement): void {
  q.append(sql` FROM post_counts counts
    JOIN LATERAL (SELECT * FROM users c WHERE c.id = counts.user_id) c ON TRUE WHERE`);
  q.append(filter);
}

export function helperHidesColumns(columns: SQLStatement) {
  const q = sql`SELECT c.id`;
  appendColumnsThenFrom(q, columns);
  return query(q);
}

function appendColumnsThenFrom(q: SQLStatement, columns: SQLStatement): void {
  q.append(columns);
  q.append(sql` FROM post_counts counts
    JOIN LATERAL (SELECT * FROM users c WHERE c.id = counts.user_id) c ON TRUE`);
}

export function helperAppendsToTwoBuilders() {
  const a = sql`SELECT o.id`;
  const b = sql`SELECT o.id`;
  appendToBoth(a, b);
  return [query(a), query(b)];
}

function appendToBoth(a: SQLStatement, b: SQLStatement): void {
  a.append(sql`, c.*`);
  b.append(sql` FROM orders o
    JOIN LATERAL (SELECT * FROM users c WHERE c.id = o.user_id) c ON TRUE`);
}
