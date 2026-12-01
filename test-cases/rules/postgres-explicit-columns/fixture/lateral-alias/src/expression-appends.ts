import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function expressionAppendInProjection(expression: SQLStatement) {
  const q = sql`SELECT posts.id, posts.title`;
  q.append(expression);
  q.append(sql`
    FROM orders
    CROSS JOIN LATERAL (
      SELECT selected.* FROM posts selected WHERE selected.user_id = orders.user_id LIMIT 1
    ) posts`);
  return query(q);
}

export function expressionAppendedByHelper(expression?: SQLStatement) {
  const q = sql`SELECT posts.id, posts.title`;
  if (expression) appendSelectExpression(q, expression, "ranking_score");
  q.append(sql`
    FROM orders
    CROSS JOIN LATERAL (
      SELECT selected.* FROM posts selected WHERE selected.user_id = orders.user_id LIMIT 1
    ) posts`);
  return query(q);
}

function appendSelectExpression(q: SQLStatement, expression: SQLStatement, alias: string): void {
  q.append(sql`, (`);
  q.append(expression);
  q.append(sql`) AS `);
  q.append(alias);
}

export function opaqueAfterProjection(filter: SQLStatement) {
  const q = sql`SELECT posts.id, posts.title`;
  q.append(sql`
    FROM orders
    CROSS JOIN LATERAL (
      SELECT selected.* FROM posts selected WHERE selected.user_id = orders.user_id LIMIT 1
    ) posts WHERE`);
  q.append(filter);
  return query(q);
}

export function expressionAppendInsideFunctionCall(expression: SQLStatement) {
  const q = sql`SELECT posts.id, COALESCE(`;
  q.append(expression);
  q.append(sql`, 0) AS ranking
    FROM orders
    CROSS JOIN LATERAL (
      SELECT selected.* FROM posts selected WHERE selected.user_id = orders.user_id LIMIT 1
    ) posts`);
  return query(q);
}

export function expressionAppendInsideExtract(expression: SQLStatement) {
  const q = sql`SELECT posts.id, EXTRACT(YEAR FROM `;
  q.append(expression);
  q.append(sql`) AS ranking
    FROM orders
    CROSS JOIN LATERAL (
      SELECT selected.* FROM posts selected WHERE selected.user_id = orders.user_id LIMIT 1
    ) posts`);
  return query(q);
}
