import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function aliasIsBaseName(extra: SQLStatement) {
  return query(sql`SELECT posts.id, posts.title FROM orders
    CROSS JOIN LATERAL (SELECT posts.* FROM posts WHERE posts.user_id = orders.user_id LIMIT 1) posts`.append(extra));
}

export function aliasIsInnerAlias(extra: SQLStatement) {
  return query(sql`SELECT u.id, u.name FROM orders o
    JOIN LATERAL (SELECT u.* FROM users u WHERE u.id = o.user_id) u ON TRUE`.append(extra));
}

export function aliasIsInnerAliasPlain() {
  return query(`SELECT u.id, u.name FROM orders o
    JOIN LATERAL (SELECT u.* FROM users u WHERE u.id = o.user_id) u ON TRUE`);
}

export function outerWholeRow(extra: SQLStatement) {
  return query(sql`SELECT u.* FROM orders o
    JOIN LATERAL (SELECT * FROM users WHERE id = o.user_id) u ON TRUE`.append(extra));
}

export function outerStar(extra: SQLStatement) {
  return query(sql`SELECT * FROM orders o
    JOIN LATERAL (SELECT * FROM posts WHERE user_id = o.user_id) p ON TRUE`.append(extra));
}

export function narrowedStarSharesLineWithFunctionStar(extra: SQLStatement) {
  return query(sql`SELECT c.id, (SELECT array_agg(p.*) FROM posts p LIMIT 1) FROM orders o JOIN LATERAL (SELECT * FROM users c WHERE c.id = o.user_id) c ON TRUE`.append(extra));
}

export function outerWholeRowInsideSameNamedBody(extra: SQLStatement) {
  return query(sql`SELECT 1 FROM (SELECT * FROM users) x,
    LATERAL (SELECT 1 FROM (SELECT x.* FROM posts p) x) l`.append(extra));
}

export function outerWholeRowBehindAliasedJoinGroup(extra: SQLStatement) {
  return query(sql`SELECT u.id, l.j FROM (SELECT * FROM users) u
    CROSS JOIN LATERAL (SELECT z.j FROM (posts u CROSS JOIN orders o) joined_rows
      CROSS JOIN LATERAL (SELECT row_to_json(u) AS j) z) l`.append(extra));
}

export function outerWholeRowInJoinCondition(extra: SQLStatement) {
  return query(sql`SELECT u.id FROM (SELECT * FROM users) u
    CROSS JOIN LATERAL (SELECT 1 FROM posts p JOIN orders o ON row_to_json(u) IS NOT NULL
      CROSS JOIN users u) l`.append(extra));
}

export function outerWholeRowBehindNonLateralBody(extra: SQLStatement) {
  return query(sql`SELECT u.id, l.j FROM (SELECT * FROM users) u
    CROSS JOIN LATERAL (SELECT z.j FROM posts u CROSS JOIN (SELECT row_to_json(u) AS j) z) l`.append(extra));
}

export function narrowedAndKeptStarsShareALine(extra: SQLStatement) {
  return query(sql`SELECT u.id, v.* FROM (SELECT * FROM users) u, (SELECT * FROM users) v`.append(extra));
}
