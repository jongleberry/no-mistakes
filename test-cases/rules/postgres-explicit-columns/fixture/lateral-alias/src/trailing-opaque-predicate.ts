import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function trailingPredicateNeedsWholeRow(predicate: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users`);
  q.append(") c ON TRUE WHERE ");
  q.append(predicate);
  return query(q);
}
