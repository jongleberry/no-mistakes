import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function cteBodyOwnTableReported(filter: SQLStatement) {
  const q = sql`WITH users AS (`;
  q.append(sql`SELECT * FROM users`);
  q.append(sql`) SELECT id FROM users`);
  q.append(filter);
  return query(q);
}

export function cteReadAfterCloseHidden(filter: SQLStatement) {
  const q = sql`WITH users AS (`;
  q.append(sql`SELECT id FROM users`);
  q.append(sql`) SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function cteBodyAndAfterCloseInSamePiece(filter: SQLStatement) {
  const q = sql`WITH users AS (`;
  q.append(sql`SELECT * FROM users
) SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function secondCteSeesFirstNotSelf(filter: SQLStatement) {
  const q = sql`WITH records AS (SELECT id FROM users), users AS (`;
  q.append(sql`SELECT * FROM records JOIN users ON records.id = users.id`);
  q.append(sql`) SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function materializedCteBodyReported(filter: SQLStatement) {
  const q = sql`WITH users(id) AS NOT MATERIALIZED (`;
  q.append(sql`SELECT * FROM users`);
  q.append(sql`) SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function splitBeforeOpeningParen(filter: SQLStatement) {
  const q = sql`WITH users AS`;
  q.append(sql`(SELECT * FROM users)`);
  q.append(sql` SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function nestedParensInsideCteBody(filter: SQLStatement) {
  const q = sql`WITH users AS (`;
  q.append(sql`SELECT id FROM narrow_tags WHERE id IN (`);
  q.append(sql`SELECT * FROM users`);
  q.append(sql`)) SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function nestedWithLeavesScopeOnClose(filter: SQLStatement) {
  const q = sql`WITH users AS (`;
  q.append(sql`WITH records AS (SELECT id FROM narrow_tags) `);
  q.append(sql`SELECT * FROM records`);
  q.append(sql`) SELECT * FROM records`);
  q.append(filter);
  return query(q);
}

export function recursiveCteSelfReadHidden(filter: SQLStatement) {
  const q = sql`WITH RECURSIVE users AS (`;
  q.append(sql`SELECT id FROM narrow_tags UNION ALL SELECT * FROM users`);
  q.append(sql`) SELECT * FROM users`);
  q.append(filter);
  return query(q);
}

export function incompleteSinglePieceOpenCteBody(filter: SQLStatement) {
  const q = sql`WITH users AS (SELECT * FROM users`;
  q.append(filter);
  return query(q);
}

export function incompleteSinglePieceClosedCteBody(filter: SQLStatement) {
  const q = sql`WITH users AS (SELECT * FROM users) SELECT * FROM users WHERE `;
  q.append(filter);
  return query(q);
}
