import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function splitLateralBody(extra: SQLStatement) {
  const q = sql`SELECT u.id, u.name FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append(") u ON TRUE");
  q.append(extra);
  return query(q);
}

export function splitLateralBodyWholeRow(extra: SQLStatement) {
  const q = sql`SELECT u.* FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users u WHERE u.id = o.user_id`);
  q.append(") u ON TRUE");
  q.append(extra);
  return query(q);
}

export function splitDerived(inner: SQLStatement) {
  return query(sql`SELECT d.* FROM (`.append(inner).append(sql`) d`));
}

export function splitCte(inner: SQLStatement) {
  return query(sql`WITH loaded AS (`.append(inner).append(sql`) SELECT loaded.* FROM loaded`));
}

export function splitCteBareStar(inner: SQLStatement) {
  return query(sql`WITH ranked AS (`.append(inner).append(sql`) SELECT * FROM ranked`));
}

export function cteDefinitionReadsSameNamedTable(extra: SQLStatement) {
  return query(sql`WITH users AS (SELECT * FROM users) SELECT * FROM users`.append(extra));
}

export function narrowedStarSharesLineWithOtherPiece(extra: SQLStatement) {
  const q = sql`SELECT p.*, c.id FROM posts p JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users`);
  q.append(") c ON TRUE");
  q.append(extra);
  return query(q);
}

export function opaqueAppendInProjection(columns: SQLStatement) {
  const q = sql`SELECT o.id`;
  q.append(columns);
  q.append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}

export function catalogView(extra: SQLStatement) {
  const q = sql`SELECT v.* FROM public.view_users_public v WHERE`;
  q.append(extra);
  return query(q);
}
